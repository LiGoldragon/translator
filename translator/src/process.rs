//! A process call, run.

use std::io::{ErrorKind, PipeReader, PipeWriter, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use nexus::{Rejection, Unanswered, Unobserved};
use process_call_library::{
    Ending, ExitCode, InputTaken, ProcessCall, ProcessCallEnd, ProcessCallable, ProcessReturn,
    ProcessSignal, Program, RealTimeSignal, StandardError, StandardInput, StandardOutput, Stopped,
    Unstarted,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{OFlags, fcntl_setfl};
use rustix::io::{Errno, ioctl_fionread};
use rustix::process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open};
use signal::MAXIMUM_SIGNAL_BYTES;

/// A call that finds its program in what its translator keeps.
pub trait Tuned: ProcessCallable {
    /// The program this call runs, as it is tuned now.
    fn program(&self) -> Option<Program>;

    /// The call made; `None` where no program is tuned, and nothing was done.
    fn run(&self) -> Option<Self::End> {
        let program = self.program()?;
        Some(self.end(self.call(program).run()))
    }
}

pub trait Returned {
    /// What the program returned, where it ran and ended; else why the Nexus
    /// has no outcome.
    fn returned(self) -> Result<ProcessReturn, Unobserved>;
}

impl Returned for ProcessCallEnd {
    fn returned(self) -> Result<ProcessReturn, Unobserved> {
        match self {
            Self::Unstarted(unstarted) => {
                Err(Unobserved::Rejection(Rejection::Unstarted(unstarted)))
            }
            Self::Stopped(stopped) => Err(Unobserved::Unanswered(Unanswered::Stopped(stopped))),
            Self::ProcessReturn(returned) => Ok(returned),
        }
    }
}

/// One program, run once: a process group of its own, with what it reads
/// written to it, what it writes kept, and an end at its timeout.
pub trait Runnable {
    fn run(&self) -> ProcessCallEnd;
}

impl Runnable for ProcessCall {
    fn run(&self) -> ProcessCallEnd {
        let mut running = match self.start() {
            Ok(running) => running,
            Err(error) => return ProcessCallEnd::Unstarted(error.unstarted()),
        };
        match running.follow() {
            Ok(returned) => ProcessCallEnd::ProcessReturn(returned),
            Err(stopped) => {
                running.kill();
                ProcessCallEnd::Stopped(stopped)
            }
        }
    }
}

struct Running<'call> {
    child: Child,
    deadline: Instant,
    input: Option<Input>,
    unwritten: &'call [u8],
    output: Pipe<ChildStdout>,
    error: Pipe<ChildStderr>,
}

/// The program's input: the end written to, until all is written, and the end
/// the program reads, kept to see what it left there.
struct Input {
    writer: Option<PipeWriter>,
    reader: PipeReader,
}

struct Pipe<Reader> {
    reader: Option<Reader>,
    kept: Vec<u8>,
}

trait Startable {
    fn start(&self) -> std::io::Result<Running<'_>>;
}

impl Startable for ProcessCall {
    fn start(&self) -> std::io::Result<Running<'_>> {
        let mut command = Command::new(&self.program.0);
        command
            .args(self.arguments.0.iter().map(|argument| &argument.0))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let (input, unwritten) = match &self.standard_input {
            StandardInput::Null => {
                command.stdin(Stdio::null());
                (None, &[][..])
            }
            StandardInput::Text(text) => {
                let (reader, writer) = std::io::pipe()?;
                command.stdin(reader.try_clone()?);
                let writer = Some(writer);
                (Some(Input { writer, reader }), text.as_bytes())
            }
        };
        let milliseconds = u64::try_from(self.timeout.0.0).unwrap_or(0);
        let mut child = command.spawn()?;
        Ok(Running {
            deadline: Instant::now() + Duration::from_millis(milliseconds),
            input,
            unwritten,
            output: Pipe {
                reader: child.stdout.take(),
                kept: Vec::new(),
            },
            error: Pipe {
                reader: child.stderr.take(),
                kept: Vec::new(),
            },
            child,
        })
    }
}

trait Following {
    /// Waits until the program ends, writing its input and keeping its output.
    fn follow(&mut self) -> Result<ProcessReturn, Stopped>;
    fn feed(&mut self) -> Result<(), Stopped>;
    fn wait(&self, ended: &OwnedFd) -> Result<(), Stopped>;
    fn input_taken(&self) -> Result<InputTaken, Stopped>;
    /// Kills the program and what it started, where it has not ended.
    fn kill(&mut self);
}

impl Following for Running<'_> {
    fn follow(&mut self) -> Result<ProcessReturn, Stopped> {
        let ended = pidfd_open(Pid::from_child(&self.child), PidfdFlags::empty())
            .map_err(|_| Stopped::Lost)?;
        if let Some(Input { writer, .. }) = &self.input {
            writer.unblock()?;
        }
        self.output.reader.unblock()?;
        self.error.reader.unblock()?;
        loop {
            // Asked before the pipes are read: what a program wrote is in them
            // once it has ended, and what it left running may hold them open.
            let status = self.child.try_wait().map_err(|_| Stopped::Lost)?;
            self.output.drain()?;
            self.error.drain()?;
            if let Some(status) = status {
                return Ok(ProcessReturn {
                    ending: status.ending(),
                    input_taken: self.input_taken()?,
                    standard_output: StandardOutput(self.output.text()?),
                    standard_error: StandardError(self.error.text()?),
                });
            }
            self.feed()?;
            self.wait(&ended)?;
        }
    }

    fn feed(&mut self) -> Result<(), Stopped> {
        let Some(Input { writer, .. }) = &mut self.input else {
            return Ok(());
        };
        while let Some(open) = writer {
            if self.unwritten.is_empty() {
                *writer = None;
                break;
            }
            match open.write(self.unwritten) {
                Ok(written) => self.unwritten = &self.unwritten[written..],
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return Err(Stopped::Lost),
            }
        }
        Ok(())
    }

    fn wait(&self, ended: &OwnedFd) -> Result<(), Stopped> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Stopped::TimedOut);
        }
        let mut watched = vec![PollFd::new(ended, PollFlags::IN)];
        if let Some(reader) = &self.output.reader {
            watched.push(PollFd::new(reader, PollFlags::IN));
        }
        if let Some(reader) = &self.error.reader {
            watched.push(PollFd::new(reader, PollFlags::IN));
        }
        if let Some(Input {
            writer: Some(writer),
            ..
        }) = &self.input
        {
            watched.push(PollFd::new(writer, PollFlags::OUT));
        }
        let left = Timespec::try_from(left).map_err(|_| Stopped::Lost)?;
        match poll(&mut watched, Some(&left)) {
            Ok(_) | Err(Errno::INTR) => Ok(()),
            Err(_) => Err(Stopped::Lost),
        }
    }

    fn input_taken(&self) -> Result<InputTaken, Stopped> {
        let left = match &self.input {
            Some(input) => ioctl_fionread(&input.reader).map_err(|_| Stopped::Lost)?,
            None => 0,
        };
        Ok(if left == 0 && self.unwritten.is_empty() {
            InputTaken::Whole
        } else {
            InputTaken::Partly
        })
    }

    fn kill(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _ = kill_process_group(Pid::from_child(&self.child), Signal::KILL);
            let _ = self.child.wait();
        }
    }
}

trait Unblocking {
    fn unblock(&self) -> Result<(), Stopped>;
}

impl<End: AsFd> Unblocking for Option<End> {
    fn unblock(&self) -> Result<(), Stopped> {
        self.iter()
            .try_for_each(|end| fcntl_setfl(end, OFlags::NONBLOCK).map_err(|_| Stopped::Lost))
    }
}

trait Draining {
    /// Keeps what is in the pipe now, up to what one signal can carry.
    fn drain(&mut self) -> Result<(), Stopped>;
    fn text(&mut self) -> Result<String, Stopped>;
}

impl<Reader: Read> Draining for Pipe<Reader> {
    fn drain(&mut self) -> Result<(), Stopped> {
        let Some(reader) = &mut self.reader else {
            return Ok(());
        };
        let room = MAXIMUM_SIGNAL_BYTES - self.kept.len() + 1;
        let read = reader.take(room as u64).read_to_end(&mut self.kept);
        if self.kept.len() > MAXIMUM_SIGNAL_BYTES {
            return Err(Stopped::OutputTooLarge);
        }
        match read {
            Ok(_) => self.reader = None,
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Err(_) => return Err(Stopped::Lost),
        }
        Ok(())
    }

    fn text(&mut self) -> Result<String, Stopped> {
        String::from_utf8(std::mem::take(&mut self.kept)).map_err(|_| Stopped::Lost)
    }
}

trait Ended {
    fn ending(&self) -> Ending;
}

impl Ended for ExitStatus {
    fn ending(&self) -> Ending {
        let Some(signal) = self.signal() else {
            return Ending::ExitCode(ExitCode(self.code().unwrap_or_default().into()));
        };
        Ending::ProcessSignal(match signal {
            libc::SIGHUP => ProcessSignal::Hangup,
            libc::SIGINT => ProcessSignal::Interrupt,
            libc::SIGQUIT => ProcessSignal::Quit,
            libc::SIGTERM => ProcessSignal::Terminate,
            libc::SIGKILL => ProcessSignal::Kill,
            libc::SIGABRT => ProcessSignal::Abort,
            libc::SIGTRAP => ProcessSignal::Trap,
            libc::SIGILL => ProcessSignal::IllegalInstruction,
            libc::SIGFPE => ProcessSignal::ArithmeticFault,
            libc::SIGSEGV => ProcessSignal::SegmentationFault,
            libc::SIGBUS => ProcessSignal::BusFault,
            libc::SIGSTKFLT => ProcessSignal::StackFault,
            libc::SIGSYS => ProcessSignal::BadSystemCall,
            libc::SIGPIPE => ProcessSignal::BrokenPipe,
            libc::SIGIO => ProcessSignal::InputPossible,
            libc::SIGPWR => ProcessSignal::PowerFailure,
            libc::SIGALRM => ProcessSignal::Alarm,
            libc::SIGVTALRM => ProcessSignal::VirtualAlarm,
            libc::SIGPROF => ProcessSignal::ProfilingAlarm,
            libc::SIGXCPU => ProcessSignal::ProcessorTimeExceeded,
            libc::SIGXFSZ => ProcessSignal::FileSizeExceeded,
            libc::SIGUSR1 => ProcessSignal::UserFirst,
            libc::SIGUSR2 => ProcessSignal::UserSecond,
            number => ProcessSignal::RealTimeSignal(RealTimeSignal(number.into())),
        })
    }
}

trait Refusing {
    fn unstarted(&self) -> Unstarted;
}

impl Refusing for std::io::Error {
    fn unstarted(&self) -> Unstarted {
        match self.raw_os_error() {
            Some(libc::ENOENT | libc::ENOTDIR) => Unstarted::NotFound,
            Some(libc::EACCES | libc::EPERM) => Unstarted::NotPermitted,
            Some(libc::ENOEXEC | libc::EISDIR | libc::EINVAL) => Unstarted::NotRunnable,
            Some(libc::ETXTBSY) => Unstarted::BeingWritten,
            Some(libc::E2BIG) => Unstarted::ArgumentsTooLarge,
            Some(libc::ENOMEM) => Unstarted::OutOfMemory,
            Some(libc::EAGAIN) => Unstarted::TooManyProcesses,
            Some(libc::EMFILE | libc::ENFILE) => Unstarted::TooManyOpenFiles,
            _ => Unstarted::Unreadable,
        }
    }
}
