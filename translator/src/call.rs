//! A program called, and every way its call can end.
//!
//! Its three standard streams are files in memory, not pipes: nothing has to
//! be fed or drained while it runs, and what it leaves running holds nobody
//! up. How far it read of its input is where that file then stands.

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{MemfdFlags, memfd_create};
use rustix::io::Errno;
use rustix::process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open};
use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus};
use translator_contract::*;

pub trait Calling {
    /// The program with these words after its own, this text to read, and
    /// this long to end, or as long as it takes.
    fn call(&self, words: &[String], input: &str, timeout: Option<Timeout>) -> ProcessCallEnd;
}

impl Calling for Program {
    fn call(&self, words: &[String], input: &str, timeout: Option<Timeout>) -> ProcessCallEnd {
        let mut running = match Running::start(self, words, input) {
            Ok(running) => running,
            Err(error) => return ProcessCallEnd::Unstarted(error.named()),
        };
        match running
            .end(timeout)
            .and_then(|status| running.returned(status, input))
        {
            Ok(returned) => ProcessCallEnd::ProcessReturn(returned),
            Err(stopped) => ProcessCallEnd::Stopped(stopped),
        }
    }
}

struct Running {
    child: Child,
    input: File,
    output: File,
    error: File,
}

trait Run: Sized {
    fn start(program: &Program, words: &[String], input: &str) -> io::Result<Self>;
    /// Waits for its end; past the timeout, kills it with all of its group.
    fn end(&mut self, timeout: Option<Timeout>) -> Result<ExitStatus, Stopped>;
    fn returned(&mut self, status: ExitStatus, input: &str) -> Result<ProcessReturn, Stopped>;
}

impl Run for Running {
    fn start(program: &Program, words: &[String], text: &str) -> io::Result<Self> {
        let (input, output, error) = (File::holding(text)?, File::holding("")?, File::holding("")?);
        let child = Command::new(&program.path.0)
            .args(program.word_vector.iter().map(|word| &word.0))
            .args(words)
            .stdin(input.try_clone()?)
            .stdout(output.try_clone()?)
            .stderr(error.try_clone()?)
            .process_group(0)
            .spawn()?;
        Ok(Self {
            child,
            input,
            output,
            error,
        })
    }

    fn end(&mut self, timeout: Option<Timeout>) -> Result<ExitStatus, Stopped> {
        let process = Pid::from_child(&self.child);
        let timeout = timeout.map(|Timeout(milliseconds)| Timespec {
            tv_sec: milliseconds / 1000,
            tv_nsec: milliseconds % 1000 * 1_000_000,
        });
        let ended = pidfd_open(process, PidfdFlags::empty())
            .and_then(|end| poll(&mut [PollFd::new(&end, PollFlags::IN)], timeout.as_ref()));
        if !matches!(ended, Ok(1)) {
            let _ = kill_process_group(process, Signal::KILL);
        }
        let status = self.child.wait().map_err(|_| Stopped::Lost)?;
        match ended {
            Ok(0) => Err(Stopped::TimedOut),
            Ok(_) => Ok(status),
            Err(_) => Err(Stopped::Lost),
        }
    }

    fn returned(&mut self, status: ExitStatus, input: &str) -> Result<ProcessReturn, Stopped> {
        let read = self.input.stream_position().map_err(|_| Stopped::Lost)?;
        Ok(ProcessReturn {
            ending: status.named(),
            input_taken: if read == input.len() as u64 {
                InputTaken::Whole
            } else {
                InputTaken::Partly
            },
            standard_output: StandardOutput(self.output.text().map_err(|_| Stopped::Lost)?),
            standard_error: StandardError(self.error.text().map_err(|_| Stopped::Lost)?),
        })
    }
}

/// A file in memory.
trait Remembering: Sized {
    fn holding(text: &str) -> io::Result<Self>;
    fn text(&mut self) -> io::Result<String>;
}

impl Remembering for File {
    fn holding(text: &str) -> io::Result<Self> {
        let mut file = File::from(memfd_create("text", MemfdFlags::CLOEXEC)?);
        file.write_all(text.as_bytes())?;
        file.rewind()?;
        Ok(file)
    }

    fn text(&mut self) -> io::Result<String> {
        let mut bytes = Vec::new();
        self.rewind()?;
        self.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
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
