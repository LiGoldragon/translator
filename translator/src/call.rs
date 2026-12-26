//! A program called, and every way its call can end.
//!
//! What it reads is a file in memory: nothing has to be fed while it runs,
//! and how far it read is where that file then stands. What it writes comes by
//! two pipes, up to a limit; its end is its own, and what it leaves running
//! holds nobody up.

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{MemfdFlags, memfd_create};
use rustix::io::{Errno, ioctl_fionbio};
use rustix::process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open};
use std::fs::File;
use std::io::{self, ErrorKind, PipeReader, Read, Seek, Write, pipe};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};
use translator_contract::*;

pub trait Calling {
    /// The program with these words after its own, this text to read, and
    /// this long to end, or as long as it takes.
    fn call(&self, words: &[String], input: &str, timeout: Option<Timeout>) -> ProcessCallEnd;
}

/// The most a program may write, on each of its two streams.
const LIMIT: usize = 8 << 20;

impl Calling for Program {
    fn call(&self, words: &[String], input: &str, timeout: Option<Timeout>) -> ProcessCallEnd {
        let mut running = match Running::start(self, words, input) {
            Ok(running) => running,
            Err(error) => return ProcessCallEnd::Unstarted(error.named()),
        };
        match running.end(timeout) {
            Ok(status) => ProcessCallEnd::ProcessReturn(running.returned(status, input)),
            Err(stopped) => {
                let _ = kill_process_group(Pid::from_child(&running.child), Signal::KILL);
                let _ = running.child.wait();
                ProcessCallEnd::Stopped(stopped)
            }
        }
    }
}

struct Running {
    child: Child,
    input: File,
    written: [Written; 2],
}

/// One pipe, until it closes, and what came by it.
struct Written(Option<PipeReader>, Vec<u8>);

trait Run: Sized {
    fn start(program: &Program, words: &[String], input: &str) -> io::Result<Self>;
    /// Follows it to its own end, or says why it has to be killed.
    fn end(&mut self, timeout: Option<Timeout>) -> Result<ExitStatus, Stopped>;
    fn returned(self, status: ExitStatus, input: &str) -> ProcessReturn;
}

impl Run for Running {
    fn start(program: &Program, words: &[String], text: &str) -> io::Result<Self> {
        let mut input = File::from(memfd_create("text", MemfdFlags::CLOEXEC)?);
        input.write_all(text.as_bytes())?;
        input.rewind()?;
        let ((output, to_output), (error, to_error)) = (pipe()?, pipe()?);
        ioctl_fionbio(&output, true)?;
        ioctl_fionbio(&error, true)?;
        let child = Command::new(&program.path.0)
            .args(program.word_vector.iter().map(|word| &word.0))
            .args(words)
            .stdin(input.try_clone()?)
            .stdout(to_output)
            .stderr(to_error)
            .process_group(0)
            .spawn()?;
        let written = [output, error].map(|pipe| Written(Some(pipe), Vec::new()));
        Ok(Self {
            child,
            input,
            written,
        })
    }

    fn end(&mut self, timeout: Option<Timeout>) -> Result<ExitStatus, Stopped> {
        let ended = pidfd_open(Pid::from_child(&self.child), PidfdFlags::empty())
            .map_err(|_| Stopped::Lost)?;
        let deadline = timeout
            .map(|Timeout(milliseconds)| Instant::now() + Duration::from_millis(milliseconds as _));
        loop {
            let left = deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()));
            if left == Some(Duration::ZERO) {
                return Err(Stopped::TimedOut);
            }
            let left = left.map(|left| Timespec {
                tv_sec: left.as_secs() as _,
                tv_nsec: left.subsec_nanos() as _,
            });
            let mut watched = vec![PollFd::new(&ended, PollFlags::IN)];
            let open = self.written.iter().filter_map(|written| written.0.as_ref());
            watched.extend(open.map(|pipe| PollFd::new(pipe, PollFlags::IN)));
            poll(&mut watched, left.as_ref()).map_err(|_| Stopped::Lost)?;
            let over = !watched[0].revents().is_empty();
            for Written(pipe, bytes) in &mut self.written {
                let Some(open) = pipe else { continue };
                let room = (LIMIT + 1 - bytes.len()) as u64;
                match open.take(room).read_to_end(bytes) {
                    Ok(_) if bytes.len() > LIMIT => return Err(Stopped::OutputTooLarge),
                    Ok(_) => *pipe = None,
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                    Err(_) => return Err(Stopped::Lost),
                }
            }
            if over {
                return self.child.wait().map_err(|_| Stopped::Lost);
            }
        }
    }

    fn returned(mut self, status: ExitStatus, input: &str) -> ProcessReturn {
        let [output, error] = self
            .written
            .map(|Written(_, bytes)| String::from_utf8_lossy(&bytes).into_owned());
        ProcessReturn {
            ending: status.named(),
            input_taken: match self.input.stream_position() {
                Ok(read) if read == input.len() as u64 => InputTaken::Whole,
                _ => InputTaken::Partly,
            },
            standard_output: StandardOutput(output),
            standard_error: StandardError(error),
        }
    }
}

/// What the system says by a number, by its name.
trait Named<Name> {
    fn named(&self) -> Name;
}

impl Named<Unstarted> for io::Error {
    fn named(&self) -> Unstarted {
        match Errno::from_io_error(self) {
            Some(Errno::NOENT | Errno::NOTDIR) => Unstarted::NotFound,
            Some(Errno::ACCESS | Errno::PERM) => Unstarted::NotPermitted,
            Some(Errno::TXTBSY) => Unstarted::BeingWritten,
            Some(Errno::IO) => Unstarted::Unreadable,
            Some(Errno::TOOBIG) => Unstarted::ArgumentsTooLarge,
            Some(Errno::NOMEM) => Unstarted::OutOfMemory,
            Some(Errno::AGAIN) => Unstarted::TooManyProcesses,
            Some(Errno::MFILE | Errno::NFILE) => Unstarted::TooManyOpenFiles,
            _ => Unstarted::NotRunnable,
        }
    }
}

impl Named<Ending> for ExitStatus {
    fn named(&self) -> Ending {
        let Some(number) = self.signal() else {
            return Ending::ExitCode(ExitCode(self.code().unwrap_or_default().into()));
        };
        Ending::ProcessSignal(match Signal::from_named_raw(number) {
            Some(Signal::HUP) => ProcessSignal::Hangup,
            Some(Signal::INT) => ProcessSignal::Interrupt,
            Some(Signal::QUIT) => ProcessSignal::Quit,
            Some(Signal::TERM) => ProcessSignal::Terminate,
            Some(Signal::KILL) => ProcessSignal::Kill,
            Some(Signal::ABORT) => ProcessSignal::Abort,
            Some(Signal::TRAP) => ProcessSignal::Trap,
            Some(Signal::ILL) => ProcessSignal::IllegalInstruction,
            Some(Signal::FPE) => ProcessSignal::ArithmeticFault,
            Some(Signal::SEGV) => ProcessSignal::SegmentationFault,
            Some(Signal::BUS) => ProcessSignal::BusFault,
            Some(Signal::STKFLT) => ProcessSignal::StackFault,
            Some(Signal::SYS) => ProcessSignal::BadSystemCall,
            Some(Signal::PIPE) => ProcessSignal::BrokenPipe,
            Some(Signal::IO) => ProcessSignal::InputPossible,
            Some(Signal::POWER) => ProcessSignal::PowerFailure,
            Some(Signal::ALARM) => ProcessSignal::Alarm,
            Some(Signal::VTALARM) => ProcessSignal::VirtualAlarm,
            Some(Signal::PROF) => ProcessSignal::ProfilingAlarm,
            Some(Signal::XCPU) => ProcessSignal::ProcessorTimeExceeded,
            Some(Signal::XFSZ) => ProcessSignal::FileSizeExceeded,
            Some(Signal::USR1) => ProcessSignal::UserFirst,
            Some(Signal::USR2) => ProcessSignal::UserSecond,
            _ => ProcessSignal::RealTimeSignal(RealTimeSignal(number.into())),
        })
    }
}
