//! What a Nexus and its translator share. A Nexus links this and no text.
//!
//! Every program of a Nexus runs in its place: the directory it is started
//! in. A [`Socket`] and an [`Archive`] are names in that directory.

#[path = "../code/contract.rs"]
mod contract;

pub use contract::*;

mod classic_stock;
mod connection;
mod limits;

pub use classic_stock::CLASSIC_STOCK_LIMITS;
pub use connection::{Connection, FirstAnswer};
pub use limits::{Limits, TextLimits};

use nexus::Unobserved;
use signal::{
    ByteViewable, FrameCapacity, FrameError, FrameReading, FrameWriting, Restorable, Signal,
    Signalizable,
};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixListener;
use std::process::exit;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};

/// One signal, said or heard on a connection.
pub trait Speaking {
    fn say(&mut self, said: &impl Signalizable) -> io::Result<()>;
    fn hear<T>(&mut self) -> io::Result<T>
    where
        Signal<T>: Restorable<T>;
}

impl<S: Read + Write> Speaking for S {
    fn say(&mut self, said: &impl Signalizable) -> io::Result<()> {
        say_frame(self, said, FrameCapacity::default())
    }

    fn hear<T>(&mut self) -> io::Result<T>
    where
        Signal<T>: Restorable<T>,
    {
        hear_frame(self, FrameCapacity::default())
    }
}

fn say_frame(
    writer: &mut impl Write,
    said: &impl Signalizable,
    capacity: FrameCapacity,
) -> io::Result<()> {
    let signal = said.signalize().map_err(io::Error::other)?;
    writer.write_frame(&signal, capacity).map_err(frame_error)
}

fn hear_frame<T>(reader: &mut impl Read, capacity: FrameCapacity) -> io::Result<T>
where
    Signal<T>: Restorable<T>,
{
    read_signal_frame::<T>(reader, capacity)?
        .restore()
        .map_err(io::Error::other)
}

fn read_signal_frame<T>(reader: &mut impl Read, capacity: FrameCapacity) -> io::Result<Signal<T>> {
    let body = reader.read_frame(capacity).map_err(frame_error)?;
    Ok(Signal::from(body.bytes().to_vec()))
}

fn frame_error(error: FrameError) -> io::Error {
    match error {
        FrameError::Io(cause) => cause,
        error => io::Error::new(io::ErrorKind::InvalidData, error),
    }
}

/// The names in a place, the same for every Nexus.
pub const NEXUS: Socket = Socket("nexus");
pub const NEXUS_META: Socket = Socket("nexus-meta");
pub const TRANSLATOR: Socket = Socket("translator");
pub const TRANSLATOR_META: Socket = Socket("translator-meta");
pub const TUNING: Socket = Socket("tuning");
pub const MATRIX: Archive = Archive("matrix.signal");
pub const PROGRAMS: Archive = Archive("programs.signal");

pub struct Socket(pub &'static str);

impl Socket {
    pub const fn with_limits(&self, limits: Limits) -> ConfiguredSocket {
        ConfiguredSocket {
            name: self.0,
            limits,
        }
    }
}

pub struct ConfiguredSocket {
    name: &'static str,
    limits: Limits,
}

/// What the wire could not do, before or after submission.
#[derive(Debug)]
pub enum CallFailure {
    Unsubmitted(io::Error),
    Unanswered(io::Error),
}

impl std::fmt::Display for CallFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsubmitted(cause) => write!(f, "unsubmitted: {cause}"),
            Self::Unanswered(cause) => write!(f, "unanswered: {cause}"),
        }
    }
}

impl From<CallFailure> for Unobserved {
    fn from(failure: CallFailure) -> Self {
        match failure {
            CallFailure::Unsubmitted(_) => Self::Unsubmitted,
            CallFailure::Unanswered(_) => Self::Unanswered,
        }
    }
}

/// One connection, one thing said on it, one answer.
pub trait Dialing {
    fn ask<O>(&self, said: &impl Signalizable) -> Result<O, Unobserved>
    where
        Signal<O>: Restorable<O>;

    fn ask_with<O>(&self, said: &impl Signalizable, first: FirstAnswer) -> Result<O, CallFailure>
    where
        Signal<O>: Restorable<O>;
}

impl Dialing for ConfiguredSocket {
    fn ask<O>(&self, said: &impl Signalizable) -> Result<O, Unobserved>
    where
        Signal<O>: Restorable<O>,
    {
        self.ask_with(said, FirstAnswer::Unbounded)
            .map_err(|failure| {
                eprintln!("{}: {failure}", self.name);
                failure.into()
            })
    }

    fn ask_with<O>(&self, said: &impl Signalizable, first: FirstAnswer) -> Result<O, CallFailure>
    where
        Signal<O>: Restorable<O>,
    {
        let mut stream =
            Connection::connect(self.name, first, self.limits).map_err(CallFailure::Unsubmitted)?;
        stream.say(said).map_err(before_first_answer)?;
        stream.hear_answer().map_err(|(cause, begun)| {
            if begun {
                CallFailure::Unanswered(cause)
            } else {
                before_first_answer(cause)
            }
        })
    }
}

/// On the classic Unix wire an unread closed connection resets or breaks
/// the pipe; EOF after a read is not evidence that a request did not run.
fn before_first_answer(cause: io::Error) -> CallFailure {
    match cause.kind() {
        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset => {
            CallFailure::Unsubmitted(cause)
        }
        _ => CallFailure::Unanswered(cause),
    }
}

/// Admission counts readers across the process, until the whole request is read.
pub trait Serving {
    fn serve(
        &self,
        answer: impl Fn(Connection) -> io::Result<()> + Clone + Send + 'static,
    ) -> io::Result<JoinHandle<()>>;
}

static WORKERS: AtomicUsize = AtomicUsize::new(0);

struct Admitted<'a>(&'a AtomicUsize);

impl<'a> Admitted<'a> {
    fn take(count: &'a AtomicUsize, ceiling: usize) -> Option<Self> {
        let mut active = count.load(Ordering::Relaxed);
        while active < ceiling {
            match count.compare_exchange_weak(
                active,
                active + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Some(Self(count)),
                Err(current) => active = current,
            }
        }
        None
    }
}

impl Drop for Admitted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Serving for ConfiguredSocket {
    fn serve(
        &self,
        answer: impl Fn(Connection) -> io::Result<()> + Clone + Send + 'static,
    ) -> io::Result<JoinHandle<()>> {
        let Self { name, limits } = *self;
        let listener = UnixListener::bind(name)?;
        thread::Builder::new().spawn(move || {
            loop {
                let stream = match listener.accept() {
                    Ok((stream, _)) => stream,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        eprintln!("{name}: {error}");
                        exit(1)
                    }
                };
                let Some(admitted) = Admitted::take(&WORKERS, limits.worker_ceiling) else {
                    // The wire does not yet say which reply type this peer expects.
                    eprintln!(
                        "{name}: refused: {} requests still being read",
                        limits.worker_ceiling
                    );
                    continue;
                };
                let stream = Connection::accepted(stream, limits, Some(admitted));
                let answer = answer.clone();
                if let Err(error) = thread::Builder::new().spawn(move || {
                    if let Err(error) = answer(stream) {
                        eprintln!("{name}: {error}");
                    }
                }) {
                    eprintln!("{name}: refused: starting a worker: {error}");
                }
            }
        })
    }
}

/// A signal at rest.
pub struct Archive(pub &'static str);

pub trait Resting {
    fn read<T>(&self) -> io::Result<T>
    where
        Signal<T>: Restorable<T>;
    /// Written whole beside the old one, then put in its place.
    fn write(&self, held: &impl Signalizable) -> io::Result<()>;
}

impl Resting for Archive {
    fn read<T>(&self) -> io::Result<T>
    where
        Signal<T>: Restorable<T>,
    {
        Signal::from(fs::read(self.0)?)
            .restore()
            .map_err(io::Error::other)
    }

    fn write(&self, held: &impl Signalizable) -> io::Result<()> {
        let next = format!("{}.{:?}", self.0, thread::current().id());
        fs::write(&next, held.signalize().map_err(io::Error::other)?.bytes())?;
        fs::rename(next, self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_socket_distinguishes_refusal_from_an_ended_call() {
        use rustix::event::{PollFd, PollFlags, poll};
        use std::time::Duration;

        let root = std::env::temp_dir().join(format!("classic-disposition-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("s");
        let listener = UnixListener::bind(&path).unwrap();
        let worker = thread::spawn(move || {
            // An unread request is reset when the connection closes.
            let (stream, _) = listener.accept().unwrap();
            let mut watched = [PollFd::new(&stream, PollFlags::IN)];
            poll(&mut watched, None).unwrap();
            drop(stream);

            // A read request without an answer is not safe to call unsubmitted.
            let (mut stream, _) = listener.accept().unwrap();
            assert_eq!(stream.hear::<Word>().unwrap().0, "request");
            drop(stream);
        });
        let socket = Socket(Box::leak(
            path.to_string_lossy().into_owned().into_boxed_str(),
        ))
        .with_limits(Limits {
            frame_deadline: Duration::from_secs(2),
            ..CLASSIC_STOCK_LIMITS
        });
        let value = Word("request".into());
        let wait = FirstAnswer::Within(Duration::from_secs(2));
        assert!(matches!(
            socket.ask_with::<Word>(&value, wait),
            Err(CallFailure::Unsubmitted(_))
        ));
        assert!(
            matches!(socket.ask_with::<Word>(&value, wait), Err(CallFailure::Unanswered(cause))
            if cause.kind() == io::ErrorKind::UnexpectedEof)
        );
        worker.join().unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_thousand_simultaneous_claims_respect_the_ceiling_and_release_it() {
        let active = AtomicUsize::new(0);
        let admitted: Vec<_> = (0..1000)
            .filter_map(|_| Admitted::take(&active, 3))
            .collect();
        assert_eq!(admitted.len(), 3);
        assert!(Admitted::take(&active, 2).is_none());
        assert_eq!(active.load(Ordering::Relaxed), 3);
        drop(admitted);
        assert_eq!(active.load(Ordering::Relaxed), 0);
        assert!(Admitted::take(&active, 2).is_some());
    }
}
