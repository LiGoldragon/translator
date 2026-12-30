//! The classic signal and EOF-delimited text on a bounded Unix connection.

use crate::{Admitted, Limits, Speaking, TextLimits, read_signal_frame, say_frame};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
    net::{self, AddressFamily, RecvFlags, SocketAddrUnix, SocketFlags, SocketType, sockopt},
};
use signal::{FrameCapacity, Restorable, Signal, Signalizable};
use std::{
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    net::Shutdown,
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};

/// How long this caller waits for the first byte of its answer.
#[derive(Clone, Copy)]
pub enum FirstAnswer {
    /// A silent but open peer may be working for any length of time.
    Unbounded,
    /// Use the caller's optional setting.
    Configured,
    /// Use this caller's already-held tuning.
    Within(Duration),
}

/// One admitted connection, with its settings held until it ends.
pub struct Connection {
    stream: UnixStream,
    limits: Limits,
    inbound: Inbound,
    admission: Mutex<Option<Admitted<'static>>>,
}

enum Inbound {
    Request(Instant),
    Answer(Option<Duration>),
}

impl Connection {
    pub(crate) fn accepted(
        stream: UnixStream,
        limits: Limits,
        admission: Option<Admitted<'static>>,
    ) -> Self {
        let deadline = Instant::now() + limits.frame_deadline;
        Self {
            stream,
            limits,
            inbound: Inbound::Request(deadline),
            admission: Mutex::new(admission),
        }
    }

    pub fn connect(path: impl AsRef<Path>, first: FirstAnswer, limits: Limits) -> io::Result<Self> {
        let first = match first {
            FirstAnswer::Unbounded => None,
            FirstAnswer::Configured => limits.first_answer_deadline,
            FirstAnswer::Within(wait) => Some(wait),
        };
        let stream = connect(path.as_ref(), Instant::now() + limits.frame_deadline)
            .map_err(|cause| phase("connecting", cause))?;
        Ok(Self {
            stream,
            limits,
            inbound: Inbound::Answer(first),
            admission: Mutex::new(None),
        })
    }

    /// The typed snapshot selected by this socket’s program.
    pub fn limits(&self) -> Limits {
        self.limits
    }

    fn request_read(&self) {
        let _ = self.admission.lock().unwrap().take();
    }

    pub fn text_limits(&self) -> TextLimits {
        self.limits.text_limits
    }

    pub fn unix(&self) -> &UnixStream {
        &self.stream
    }

    /// Looks at the first request byte without consuming it or renewing the deadline.
    pub fn brings_signal(&self) -> io::Result<bool> {
        let (deadline, _, stage) = self.inbound();
        let mut first = [0];
        loop {
            self.stream.set_read_timeout(remaining(deadline, stage)?)?;
            match net::recv(&self.stream, &mut first, RecvFlags::PEEK) {
                Ok((_, 0)) => return Err(phase(stage, ErrorKind::UnexpectedEof.into())),
                Ok(_) => return Ok(first == [0]),
                Err(Errno::INTR) => continue,
                Err(e) => return Err(phase(stage, e.into())),
            }
        }
    }

    pub fn submit_text(&self, text: &str) -> io::Result<()> {
        self.write_text(text)?;
        self.stream.shutdown(Shutdown::Write)
    }

    pub fn read_text(&self) -> io::Result<String> {
        let mut bytes = Vec::new();
        self.reader()
            .take(self.limits.frame_capacity_bytes as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > self.limits.frame_capacity_bytes {
            return Err(text_limit(self.limits.frame_capacity_bytes));
        }
        self.request_read();
        if bytes.is_empty() {
            return Err(phase(self.inbound().2, ErrorKind::UnexpectedEof.into()));
        }
        String::from_utf8(bytes).map_err(|cause| io::Error::new(ErrorKind::InvalidData, cause))
    }

    /// Listener's continuing text replies use newline-separated datoms.
    /// A newline inside paired guillemets is still part of its datom.
    pub fn copy_text_answers(&self, mut output: impl Write) -> io::Result<()> {
        let mut reader = BufReader::new(self.reader());
        let mut any = false;
        let mut depth = 0usize;
        loop {
            let mut left = self.limits.frame_capacity_bytes;
            loop {
                let mut part = Vec::new();
                let read = reader
                    .by_ref()
                    .take(left as u64 + 1)
                    .read_until(b'\n', &mut part)?;
                if read > left {
                    return Err(text_limit(self.limits.frame_capacity_bytes));
                }
                if read == 0 {
                    return if any {
                        Ok(())
                    } else {
                        Err(phase(self.inbound().2, ErrorKind::UnexpectedEof.into()))
                    };
                }
                left -= read;
                any = true;
                let text = std::str::from_utf8(&part)
                    .map_err(|cause| io::Error::new(ErrorKind::InvalidData, cause))?;
                let mut escaped = false;
                for character in text.chars() {
                    match character {
                        '«' if !escaped => depth += 1,
                        '»' if !escaped => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    escaped = character == '\\' && !escaped;
                }
                output.write_all(&part)?;
                if part.last() == Some(&b'\n') && depth == 0 {
                    output.flush()?;
                    let (_, finish, stage) = self.inbound();
                    let buffered = !reader.buffer().is_empty();
                    let read = reader.get_mut();
                    read.deadline = if buffered {
                        Some(Instant::now() + self.limits.frame_deadline)
                    } else {
                        None
                    };
                    read.finish = if buffered { None } else { finish };
                    read.stage = if buffered {
                        "finishing the answer"
                    } else {
                        stage
                    };
                    break;
                }
            }
        }
    }

    pub fn write_text(&self, word: &str) -> io::Result<()> {
        if word.len() > self.limits.frame_capacity_bytes {
            return Err(text_limit(self.limits.frame_capacity_bytes));
        }
        self.writer().write_all(word.as_bytes())
    }

    pub fn send_signal(&self, said: &impl Signalizable) -> io::Result<()> {
        say_frame(
            &mut self.writer(),
            said,
            FrameCapacity::from(self.limits.frame_capacity_bytes),
        )
    }

    fn inbound(&self) -> (Option<Instant>, Option<Duration>, &'static str) {
        match self.inbound {
            Inbound::Request(deadline) => (Some(deadline), None, "reading the request"),
            Inbound::Answer(first) => (
                first.map(|wait| Instant::now() + wait),
                Some(self.limits.frame_deadline),
                "waiting for the first byte of the answer",
            ),
        }
    }

    fn reader(&self) -> Reading<'_> {
        let (deadline, finish, stage) = self.inbound();
        Reading {
            stream: &self.stream,
            deadline,
            finish,
            stage,
            begun: false,
        }
    }

    fn writer(&self) -> Writing<'_> {
        Writing {
            stream: &self.stream,
            deadline: Instant::now() + self.limits.frame_deadline,
            stage: match self.inbound {
                Inbound::Request(_) => "sending the answer",
                Inbound::Answer(_) => "sending the request",
            },
        }
    }
}

impl AsFd for Connection {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }
}

impl Connection {
    pub(crate) fn hear_answer<T>(&self) -> Result<T, (io::Error, bool)>
    where
        Signal<T>: Restorable<T>,
    {
        let mut reader = self.reader();
        let frame = read_signal_frame::<T>(
            &mut reader,
            FrameCapacity::from(self.limits.frame_capacity_bytes),
        )
        .map_err(|cause| (cause, reader.begun))?;
        self.request_read();
        frame
            .restore()
            .map_err(|cause| (io::Error::other(cause), true))
    }
}

impl Speaking for Connection {
    fn say(&mut self, said: &impl Signalizable) -> io::Result<()> {
        self.send_signal(said)
    }

    fn hear<T>(&mut self) -> io::Result<T>
    where
        Signal<T>: Restorable<T>,
    {
        self.hear_answer().map_err(|(cause, _)| cause)
    }
}

struct Reading<'a> {
    stream: &'a UnixStream,
    deadline: Option<Instant>,
    finish: Option<Duration>,
    stage: &'static str,
    begun: bool,
}

impl Read for Reading<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.stream
            .set_read_timeout(remaining(self.deadline, self.stage)?)?;
        let count = self
            .stream
            .read(into)
            .map_err(|error| phase(self.stage, error))?;
        self.begun |= count > 0;
        remaining(self.deadline, self.stage)?;
        if count > 0
            && let Some(finish) = self.finish.take()
        {
            self.deadline = Some(Instant::now() + finish);
            self.stage = "finishing the answer";
        }
        Ok(count)
    }
}

struct Writing<'a> {
    stream: &'a UnixStream,
    deadline: Instant,
    stage: &'static str,
}

impl Write for Writing<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream
            .set_write_timeout(remaining(Some(self.deadline), self.stage)?)?;
        let count = self
            .stream
            .write(bytes)
            .map_err(|error| phase(self.stage, error))?;
        remaining(Some(self.deadline), self.stage)?;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

fn remaining(deadline: Option<Instant>, stage: &'static str) -> io::Result<Option<Duration>> {
    deadline
        .map(|deadline| {
            deadline
                .checked_duration_since(Instant::now())
                .filter(|wait| !wait.is_zero())
                .ok_or_else(|| phase(stage, ErrorKind::TimedOut.into()))
        })
        .transpose()
}

fn phase(stage: &'static str, cause: io::Error) -> io::Error {
    let kind = match cause.kind() {
        ErrorKind::Interrupted => return cause,
        ErrorKind::WouldBlock => ErrorKind::TimedOut,
        kind => kind,
    };
    if kind == ErrorKind::TimedOut {
        return io::Error::new(kind, format!("{stage}: deadline elapsed"));
    }
    io::Error::new(kind, format!("{stage}: {cause}"))
}

fn text_limit(bytes: usize) -> io::Error {
    io::Error::new(
        ErrorKind::InvalidData,
        format!("text exceeds the {bytes}-byte limit"),
    )
}

fn connect(path: &Path, deadline: Instant) -> io::Result<UnixStream> {
    let address = SocketAddrUnix::new(path)?;
    let fd = net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
        None,
    )?;
    loop {
        let _ = remaining(Some(deadline), "connecting")?;
        match net::connect(&fd, &address) {
            Ok(()) => break,
            Err(Errno::INTR) => continue,
            Err(Errno::INPROGRESS | Errno::ALREADY) => {
                let mut fds = [PollFd::new(&fd, PollFlags::OUT)];
                loop {
                    let wait =
                        remaining(Some(deadline), "connecting")?.expect("a connect deadline");
                    let timeout = Timespec {
                        tv_sec: wait.as_secs() as _,
                        tv_nsec: wait.subsec_nanos().into(),
                    };
                    match poll(&mut fds, Some(&timeout)) {
                        Ok(0) => return Err(ErrorKind::TimedOut.into()),
                        Ok(_) => break,
                        Err(Errno::INTR) => continue,
                        Err(error) => return Err(error.into()),
                    }
                }
                sockopt::socket_error(&fd)??;
                break;
            }
            // On Linux a full Unix listen queue refuses this nonblocking
            // connection; no retry is implicit in the classic protocol.
            Err(Errno::AGAIN) => {
                return Err(io::Error::new(
                    ErrorKind::ConnectionRefused,
                    "listen queue is full",
                ));
            }
            Err(error) => return Err(error.into()),
        }
    }
    let _ = remaining(Some(deadline), "connecting")?;
    let stream = UnixStream::from(fd);
    stream.set_nonblocking(false)?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::{self, sleep};

    const SHORT: Duration = Duration::from_millis(180);
    const LONG: Duration = Duration::from_millis(480);

    fn limits(text: usize) -> Limits {
        Limits {
            frame_deadline: SHORT,
            frame_capacity_bytes: text,
            text_limits: TextLimits {
                node_limit: 32,
                depth_limit: 8,
            },
            worker_ceiling: 2,
            first_answer_deadline: None,
        }
    }

    fn answer(stream: UnixStream, first: Option<Duration>) -> Connection {
        Connection {
            stream,
            limits: limits(32),
            inbound: Inbound::Answer(first),
            admission: Mutex::new(None),
        }
    }

    #[test]
    fn whole_requests_release_admission_while_the_connection_remains_open() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static READERS: AtomicUsize = AtomicUsize::new(0);
        let (left, mut text_peer) = UnixStream::pair().unwrap();
        let text = Connection::accepted(left, limits(32), Admitted::take(&READERS, 1));
        text_peer.write_all(b"Name").unwrap();
        assert!(!text.brings_signal().unwrap());
        assert!(Admitted::take(&READERS, 1).is_none());
        text_peer.shutdown(Shutdown::Write).unwrap();
        assert_eq!(text.read_text().unwrap(), "Name");

        let (left, mut signal_peer) = UnixStream::pair().unwrap();
        let permit =
            Admitted::take(&READERS, 1).expect("text dispatch has its own live connection");
        let mut signal = Connection::accepted(left, limits(256), Some(permit));
        signal_peer.say(&crate::Word("next".into())).unwrap();
        assert_eq!(signal.hear::<crate::Word>().unwrap().0, "next");
        assert_eq!(READERS.load(Ordering::Relaxed), 0);

        // Both former readers still have a working channel to their callers.
        text.write_text("Text").unwrap();
        signal.say(&crate::Word("Signal".into())).unwrap();
        let mut answer = [0; 4];
        text_peer.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"Text");
        assert_eq!(signal_peer.hear::<crate::Word>().unwrap().0, "Signal");
    }

    #[test]
    fn a_stalled_read_holds_its_slot_only_until_the_failed_reader_exits() {
        use std::sync::atomic::AtomicUsize;
        static READERS: AtomicUsize = AtomicUsize::new(0);
        let (left, mut peer) = UnixStream::pair().unwrap();
        let request = Connection::accepted(left, limits(32), Admitted::take(&READERS, 1));
        peer.write_all(b"partial").unwrap();
        assert!(Admitted::take(&READERS, 1).is_none());
        assert_eq!(request.read_text().unwrap_err().kind(), ErrorKind::TimedOut);
        drop(request);
        assert!(Admitted::take(&READERS, 1).is_some());
    }

    #[test]
    fn absent_first_word_is_bounded_only_by_caller_opt_in() {
        let (left, _still_there) = UnixStream::pair().unwrap();
        let error = answer(left, Some(SHORT)).read_text().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        assert!(error.to_string().contains("first byte"));

        let (left, mut working) = UnixStream::pair().unwrap();
        let peer = thread::spawn(move || {
            sleep(LONG);
            working.write_all(b"Answered").unwrap();
        });
        assert_eq!(answer(left, None).read_text().unwrap(), "Answered");
        peer.join().unwrap();
    }

    #[test]
    fn a_frame_started_and_left_open_has_a_completion_deadline() {
        let (left, mut peer) = UnixStream::pair().unwrap();
        peer.write_all(&[0, 0]).unwrap();
        let error = answer(left, None).hear::<crate::Word>().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        assert!(error.to_string().contains("finishing the answer"));
    }

    #[test]
    fn a_request_ages_from_admission_even_during_classification() {
        let (left, mut peer) = UnixStream::pair().unwrap();
        let request = Connection::accepted(left, limits(32), None);
        peer.write_all(b"D").unwrap();
        assert!(!request.brings_signal().unwrap());
        sleep(LONG);
        let error = request.read_text().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
    }

    #[test]
    fn one_extra_byte_refuses_without_waiting_for_eof() {
        let (left, mut peer) = UnixStream::pair().unwrap();
        let request = Connection::accepted(left, limits(8), None);
        peer.write_all(b"012345678").unwrap();
        let error = request.read_text().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert!(error.to_string().contains("8-byte"));

        let (left, mut peer) = UnixStream::pair().unwrap();
        let request = Connection::accepted(left, limits(8), None);
        peer.write_all(b"01234567").unwrap();
        peer.shutdown(Shutdown::Write).unwrap();
        assert_eq!(request.read_text().unwrap(), "01234567");
    }

    #[test]
    fn a_signal_declared_above_frame_capacity_is_refused_before_its_body() {
        let (left, mut peer) = UnixStream::pair().unwrap();
        peer.write_all(&33_u32.to_be_bytes()).unwrap();
        let error = answer(left, None).hear::<crate::Word>().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert!(error.to_string().contains("32 byte capacity"));
    }

    #[test]
    fn the_first_wait_does_not_mask_a_peer_that_closed() {
        let (left, peer) = UnixStream::pair().unwrap();
        drop(peer);
        assert_eq!(
            answer(left, None).read_text().unwrap_err().kind(),
            ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn text_lines_preserve_a_newline_inside_guillemets() {
        let (left, mut peer) = UnixStream::pair().unwrap();
        peer.write_all("S.«a\nb»\nT.z\n".as_bytes()).unwrap();
        peer.shutdown(Shutdown::Write).unwrap();
        let mut output = Vec::new();
        answer(left, None).copy_text_answers(&mut output).unwrap();
        assert_eq!(output, "S.«a\nb»\nT.z\n".as_bytes());
    }
}
