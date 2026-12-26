//! A process call, run: its program asked of the translator's own Matrix,
//! the process followed to its end, and that end handed to the call to name.

use crate::{
    Argument, Executable, ExitCode, InputTaken, Kept, OutputLimit, ProcessCallEnd, ProcessCallable,
    ProcessSignal, RealTimeSignal, Returned, StandardError, StandardOutput, Stopped, Text, Timeout,
    Tuned, Unstarted,
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fd::AsFd,
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    io::Errno,
    process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open},
};
use std::{
    os::unix::process::{CommandExt, ExitStatusExt},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// Running a call. `run` is handed nothing: it reads the Matrix of the
/// translator it runs in, and the call picks its own program out of it.
pub trait Running: ProcessCallable {
    fn run(&self) -> Self::End;
}

impl<C> Running for C
where
    C: ProcessCallable,
    C::Tuning: Tuned,
{
    fn run(&self) -> C::End {
        let Ok(tuning) = C::Tuning::read() else {
            return self.end(ProcessCallEnd::Untuned);
        };
        let output_limit = tuning.output_limit();
        let Some(executable) = self.executable(tuning) else {
            return self.end(ProcessCallEnd::Untuned);
        };
        let process = Process {
            executable,
            arguments: self.arguments(),
            input: self.input(),
            timeout: self.timeout(),
            output_limit,
        };
        self.end(process.follow())
    }
}

/// One process, as the system is asked for it. It is started in a group of
/// its own, so that stopping it stops what it started. Its end is the
/// program's own exit: what it left running is not waited for. What it wrote
/// that is no text is shown with the mark of what could not be read.
struct Process {
    executable: Executable,
    arguments: Vec<Argument>,
    input: Option<Text>,
    timeout: Timeout,
    output_limit: OutputLimit,
}

/// Following a process from its start to its end.
trait Following {
    fn follow(self) -> ProcessCallEnd;
}

/// Stopping a process that is not let to end by itself.
trait Stopping {
    fn stop(&mut self, stopped: Stopped) -> ProcessCallEnd;
}

/// Taking what a pipe holds now, without waiting for more.
trait Draining {
    fn drain(&mut self, into: &mut Vec<u8>, limit: usize);
}

/// A pipe that neither read nor write waits on.
trait Unblocking {
    fn unblock(&self) -> bool;
}

impl Following for Process {
    fn follow(self) -> ProcessCallEnd {
        let mut command = Command::new(&self.executable.0);
        command
            .args(self.arguments.iter().map(|argument| &argument.0))
            .stdin(if self.input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => return ProcessCallEnd::Unstarted(Unstarted::from(error)),
        };
        let input = self
            .input
            .map(|text| text.0.into_bytes())
            .unwrap_or_default();
        let limit = usize::try_from(self.output_limit.0.0).unwrap_or_default();
        let wait = Duration::from_millis(u64::try_from(self.timeout.0.0).unwrap_or_default());
        let deadline = Instant::now() + wait;
        let mut feed = child.stdin.take();
        let mut output = child.stdout.take();
        let mut errors = child.stderr.take();
        let ended = pidfd_open(Pid::from_child(&child), PidfdFlags::empty());
        let unblocked = feed.as_ref().is_none_or(Unblocking::unblock)
            && output.as_ref().is_some_and(Unblocking::unblock)
            && errors.as_ref().is_some_and(Unblocking::unblock);
        let Ok(ended) = ended else {
            return child.stop(Stopped::Lost);
        };
        if !unblocked {
            return child.stop(Stopped::Lost);
        }
        let (mut written, mut standard_output, mut standard_error) = (0, Vec::new(), Vec::new());
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return child.stop(Stopped::TimedOut);
            }
            let mut watched = vec![PollFd::new(&ended, PollFlags::IN)];
            if let Some(pipe) = &output {
                watched.push(PollFd::from_borrowed_fd(pipe.as_fd(), PollFlags::IN));
            }
            if let Some(pipe) = &errors {
                watched.push(PollFd::from_borrowed_fd(pipe.as_fd(), PollFlags::IN));
            }
            if let Some(pipe) = &feed {
                watched.push(PollFd::from_borrowed_fd(pipe.as_fd(), PollFlags::OUT));
            }
            let timespec = Timespec {
                tv_sec: i64::try_from(remaining.as_secs()).unwrap_or(i64::MAX),
                tv_nsec: remaining.subsec_nanos().into(),
            };
            match poll(&mut watched, Some(&timespec)) {
                Ok(_) | Err(Errno::INTR) => {}
                Err(_) => return child.stop(Stopped::Lost),
            }
            let has_ended = !watched[0].revents().is_empty();
            drop(watched);
            if let Some(pipe) = &feed {
                match rustix::io::write(pipe, &input[written..]) {
                    Ok(count) => written += count,
                    Err(Errno::AGAIN | Errno::INTR) => {}
                    Err(_) => feed = None,
                }
                if written == input.len() {
                    feed = None;
                }
            }
            output.drain(&mut standard_output, limit);
            errors.drain(&mut standard_error, limit);
            if standard_output.len() + standard_error.len() > limit {
                return child.stop(Stopped::OutputTooLarge);
            }
            if has_ended {
                break;
            }
        }
        let Ok(status) = child.wait() else {
            return ProcessCallEnd::Stopped(Stopped::Lost);
        };
        match (status.code(), status.signal()) {
            (Some(code), _) => ProcessCallEnd::Returned(Returned {
                exit_code: ExitCode(code.into()),
                input_taken: if written == input.len() {
                    InputTaken::Whole
                } else {
                    InputTaken::Partly
                },
                standard_output: StandardOutput(
                    String::from_utf8_lossy(&standard_output).into_owned(),
                ),
                standard_error: StandardError(
                    String::from_utf8_lossy(&standard_error).into_owned(),
                ),
            }),
            (None, Some(number)) => ProcessCallEnd::ProcessSignal(ProcessSignal::from(number)),
            (None, None) => ProcessCallEnd::Stopped(Stopped::Lost),
        }
    }
}

impl Stopping for Child {
    fn stop(&mut self, stopped: Stopped) -> ProcessCallEnd {
        let _ = kill_process_group(Pid::from_child(self), Signal::KILL);
        let _ = self.wait();
        ProcessCallEnd::Stopped(stopped)
    }
}

impl<Pipe: AsFd> Unblocking for Pipe {
    fn unblock(&self) -> bool {
        fcntl_getfl(self)
            .and_then(|flags| fcntl_setfl(self, flags | OFlags::NONBLOCK))
            .is_ok()
    }
}

impl<Pipe: AsFd> Draining for Option<Pipe> {
    fn drain(&mut self, into: &mut Vec<u8>, limit: usize) {
        let mut buffer = [0u8; 8192];
        while let Some(pipe) = self {
            if into.len() > limit {
                break;
            }
            match rustix::io::read(&*pipe, &mut buffer[..]) {
                Ok(0) => *self = None,
                Ok(count) => into.extend_from_slice(&buffer[..count]),
                Err(Errno::INTR) => {}
                Err(Errno::AGAIN) => break,
                Err(_) => *self = None,
            }
        }
    }
}

/// Why the system started no program, by its name.
impl From<std::io::Error> for Unstarted {
    fn from(error: std::io::Error) -> Self {
        match Errno::from_io_error(&error) {
            Some(Errno::NOENT | Errno::NOTDIR) => Self::NotFound,
            Some(Errno::ACCESS | Errno::PERM) => Self::NotPermitted,
            Some(Errno::NOEXEC | Errno::ISDIR) => Self::NotRunnable,
            Some(Errno::TXTBSY) => Self::BeingWritten,
            Some(Errno::TOOBIG) => Self::ArgumentsTooLarge,
            Some(Errno::NOMEM) => Self::OutOfMemory,
            Some(Errno::AGAIN) => Self::TooManyProcesses,
            Some(Errno::MFILE | Errno::NFILE) => Self::TooManyOpenFiles,
            _ => Self::SystemRefused,
        }
    }
}

/// The signal that ended a process, by its name.
impl From<i32> for ProcessSignal {
    fn from(number: i32) -> Self {
        match number {
            1 => Self::Hangup,
            2 => Self::Interrupt,
            3 => Self::Quit,
            4 => Self::IllegalInstruction,
            5 => Self::Trap,
            6 => Self::Abort,
            7 => Self::BusFault,
            8 => Self::ArithmeticFault,
            9 => Self::Kill,
            10 => Self::UserFirst,
            11 => Self::SegmentationFault,
            12 => Self::UserSecond,
            13 => Self::BrokenPipe,
            14 => Self::Alarm,
            15 => Self::Terminate,
            16 => Self::StackFault,
            17 => Self::ChildChanged,
            18 => Self::Continue,
            19 => Self::Stop,
            20 => Self::TerminalStop,
            21 => Self::TerminalInput,
            22 => Self::TerminalOutput,
            23 => Self::UrgentData,
            24 => Self::ProcessorTimeExceeded,
            25 => Self::FileSizeExceeded,
            26 => Self::VirtualAlarm,
            27 => Self::ProfilingAlarm,
            28 => Self::WindowChanged,
            29 => Self::InputPossible,
            30 => Self::PowerFailure,
            31 => Self::BadSystemCall,
            other => Self::RealTimeSignal(RealTimeSignal(other.into())),
        }
    }
}
