//! A program called within its bounds.
//!
//! One call runs one program as a process group of its own, reading nothing
//! or the one text the call carries, and keeps what it wrote on both pipes
//! while the two together stay within signal's own maximum. The call waits on
//! events: the input able to take more of its text, a pipe with something to
//! read or closed, the program's end, the deadline. A program that ends or
//! closes its input before the text is written whole has failed nothing: the
//! rest is dropped. Crossing the limit or reaching the deadline kills the
//! whole group and reaps the program before the call returns.

use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::fcntl::{FcntlArg, OFlag, fcntl};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

use nexus::{Rejection, Unobserved};

use signal::MAXIMUM_SIGNAL_BYTES;

use crate::generated::{
    Emittable, Ending, ErrorNumber, ExitCode, ProcessCall, ProcessCallEnd, ProcessReturn,
    SignalNumber, StandardError, StandardInput, StandardOutput, Stopped, Timeout, Unstarted,
};

/// A process call emitted: what the program returned, or how the call went
/// unobserved. An [`Unstarted`] program is [`Rejection::Unadmitted`], nothing
/// having been done; a [`Stopped`] one is [`Unobserved::Unanswered`], as it
/// may have done its work.
impl Emittable for ProcessCall {
    type Outcome = ProcessReturn;

    fn emit(&self) -> Result<ProcessReturn, Unobserved> {
        match self.called() {
            ProcessCallEnd::ProcessReturn(returned) => Ok(returned),
            ProcessCallEnd::Unstarted(_) => Err(Unobserved::Rejected(Rejection::Unadmitted)),
            ProcessCallEnd::Stopped(_) => Err(Unobserved::Unanswered),
        }
    }
}

impl ProcessCall {
    /// The call made, and how it ended.
    pub fn called(&self) -> ProcessCallEnd {
        let limits = self.timeout.limits();
        let mut command = Command::new(&self.program.0);
        command
            .args(self.arguments.0.iter().map(|argument| &argument.0))
            .stdin(self.standard_input.opening())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => return ProcessCallEnd::Unstarted(error.into()),
        };
        let running = Running {
            input: Feed {
                writer: child.stdin.take(),
                unwritten: self.standard_input.text(),
            },
            stdout: Pipe {
                reader: child.stdout.take(),
                kept: Vec::new(),
            },
            stderr: Pipe {
                reader: child.stderr.take(),
                kept: Vec::new(),
            },
            child,
            limits,
        };
        match running.collected() {
            Ok(returned) => ProcessCallEnd::ProcessReturn(returned),
            Err(stopped) => ProcessCallEnd::Stopped(stopped),
        }
    }
}

/// Why the system started no program. A call it never saw, one with a NUL
/// byte in it, is refused as the system refuses an invalid argument.
impl From<std::io::Error> for Unstarted {
    fn from(error: std::io::Error) -> Self {
        match Errno::from_raw(error.raw_os_error().unwrap_or(Errno::EINVAL as i32)) {
            Errno::ENOENT => Self::NotFound,
            Errno::EACCES | Errno::EPERM => Self::NotPermitted,
            Errno::ENOEXEC => Self::NotRunnable,
            errno => Self::SystemRefused(ErrorNumber(i64::from(errno as i32))),
        }
    }
}

impl From<ExitStatus> for Ending {
    fn from(status: ExitStatus) -> Self {
        match status.signal() {
            Some(signal) => Self::Signaled(SignalNumber(i64::from(signal))),
            None => Self::Exited(ExitCode(i64::from(status.code().unwrap_or_default()))),
        }
    }
}

/// The bounds of one call, as the moment it ends at and the bytes it keeps:
/// as many as one Signal may carry, signal's own maximum, so a return that
/// grows past what could be answered is not held.
struct Limits {
    deadline: Instant,
    output: usize,
}

trait Bounding {
    /// The limits of a call beginning now. No time at all, or less, is past
    /// as the call begins.
    fn limits(&self) -> Limits;
}

impl Bounding for Timeout {
    fn limits(&self) -> Limits {
        let milliseconds = u32::try_from(self.0.0.max(0)).unwrap_or(u32::MAX);
        Limits {
            deadline: Instant::now() + Duration::from_millis(u64::from(milliseconds)),
            output: MAXIMUM_SIGNAL_BYTES,
        }
    }
}

trait Supplying {
    /// How the program's standard input is opened: on nothing, or as a pipe
    /// the call writes the text to.
    fn opening(&self) -> Stdio;

    /// The text the program is to read, empty where it reads nothing.
    fn text(&self) -> &[u8];
}

impl Supplying for StandardInput {
    fn opening(&self) -> Stdio {
        match self {
            Self::Null => Stdio::null(),
            Self::Text(_) => Stdio::piped(),
        }
    }

    fn text(&self) -> &[u8] {
        match self {
            Self::Null => &[],
            Self::Text(text) => text.as_bytes(),
        }
    }
}

trait Unblocking {
    /// Sets the pipe's end to answer a read or a write at once, with what it
    /// holds or what it took.
    fn unblocked(&self) -> Result<(), Stopped>;
}

impl<End: AsFd> Unblocking for Option<End> {
    fn unblocked(&self) -> Result<(), Stopped> {
        let Some(end) = self else {
            return Ok(());
        };
        let flags = fcntl(end, FcntlArg::F_GETFL)?;
        let flags = OFlag::from_bits_truncate(flags) | OFlag::O_NONBLOCK;
        fcntl(end, FcntlArg::F_SETFL(flags))?;
        Ok(())
    }
}

/// The standard input of a running program: its writing end while it is
/// open, and what of the call's text is still to write.
struct Feed<'text> {
    writer: Option<ChildStdin>,
    unwritten: &'text [u8],
}

trait Feeding {
    /// Writes as much of the text as the program takes now, and closes the
    /// writing end once the text is written whole or the program reads no
    /// more of it.
    fn fed(&mut self) -> Result<(), Stopped>;
}

impl Feeding for Feed<'_> {
    fn fed(&mut self) -> Result<(), Stopped> {
        let Some(writer) = &mut self.writer else {
            return Ok(());
        };
        while !self.unwritten.is_empty() {
            match writer.write(self.unwritten) {
                // A pipe that takes nothing of a text takes no more of it.
                Ok(0) => break,
                Ok(written) => self.unwritten = &self.unwritten[written..],
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                // The program ended or closed its input: it reads no more,
                // and the rest is dropped. A Rust program ignores SIGPIPE,
                // so such a write is this error and no signal.
                Err(error) if error.kind() == ErrorKind::BrokenPipe => break,
                Err(_) => return Err(Stopped::Lost),
            }
        }
        // Closing the writing end is the text's end, as the program reads it.
        self.writer = None;
        Ok(())
    }
}

/// One pipe of a running program: its reading end while it is open, and what
/// the program has written on it so far.
struct Pipe<Reader> {
    reader: Option<Reader>,
    kept: Vec<u8>,
}

trait Draining {
    /// Keeps everything the pipe holds now, while that stays within `room`
    /// bytes, and closes the reading end at the pipe's end.
    fn drained(&mut self, room: usize) -> Result<(), Stopped>;

    /// What was kept, as text: a byte that is none stands as a replacement.
    fn text(&self) -> String;
}

impl<Reader: Read + AsFd> Draining for Pipe<Reader> {
    fn drained(&mut self, room: usize) -> Result<(), Stopped> {
        let Some(reader) = &mut self.reader else {
            return Ok(());
        };
        // One byte past the room tells a pipe that crossed it from one that
        // filled it.
        let within = u64::try_from(room).map_or(u64::MAX, |room| room.saturating_add(1));
        let held = self.kept.len();
        let read = reader.by_ref().take(within).read_to_end(&mut self.kept);
        if self.kept.len() - held > room {
            return Err(Stopped::OutputTooLarge);
        }
        match read {
            Ok(_) => {
                self.reader = None;
                Ok(())
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(()),
            Err(_) => Err(Stopped::Lost),
        }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.kept).into_owned()
    }
}

/// A pipe or an end the system would not follow.
impl From<Errno> for Stopped {
    fn from(_: Errno) -> Self {
        Self::Lost
    }
}

/// A program running: the child, its input, its two pipes, and the limits it
/// runs within.
struct Running<'text> {
    child: Child,
    input: Feed<'text>,
    stdout: Pipe<ChildStdout>,
    stderr: Pipe<ChildStderr>,
    limits: Limits,
}

trait Collecting: Sized {
    /// Waits the program out and hands back what it returned. A program that
    /// returns nothing is killed with its whole group and reaped first.
    fn collected(self) -> Result<ProcessReturn, Stopped>;

    /// Feeds the program its text and keeps what both pipes write until the
    /// program has ended and both have closed, waiting on each event in turn.
    /// Text the program has not taken by then is dropped.
    fn collect(&mut self) -> Result<ProcessReturn, Stopped>;

    /// The bytes still to keep before both pipes together reach the limit.
    fn room(&self) -> usize;

    /// Waits for the next event: the open input able to take more or closed
    /// by the program, an open pipe with something to read or closed, or the
    /// program's end, `ended`, while it has not `exited`. The deadline
    /// reached is the error.
    fn awaited(&self, ended: &OwnedFd, exited: bool) -> Result<(), Stopped>;

    /// Kills the program's whole group and reaps the program.
    fn terminate(&mut self);
}

impl Collecting for Running<'_> {
    fn collected(mut self) -> Result<ProcessReturn, Stopped> {
        let collected = self.collect();
        if collected.is_err() {
            self.terminate();
        }
        collected
    }

    fn collect(&mut self) -> Result<ProcessReturn, Stopped> {
        let ended = rustix::process::pidfd_open(
            rustix::process::Pid::from_child(&self.child),
            rustix::process::PidfdFlags::empty(),
        )
        .map_err(|_| Stopped::Lost)?;
        self.input.writer.unblocked()?;
        self.stdout.reader.unblocked()?;
        self.stderr.reader.unblocked()?;
        let mut exited = None;
        loop {
            self.input.fed()?;
            let room = self.room();
            self.stdout.drained(room)?;
            let room = self.room();
            self.stderr.drained(room)?;
            if exited.is_none() {
                exited = self.child.try_wait().map_err(|_| Stopped::Lost)?;
            }
            if let Some(status) = exited
                && self.stdout.reader.is_none()
                && self.stderr.reader.is_none()
            {
                return Ok(ProcessReturn {
                    ending: status.into(),
                    standard_output: StandardOutput(self.stdout.text()),
                    standard_error: StandardError(self.stderr.text()),
                });
            }
            self.awaited(&ended, exited.is_some())?;
        }
    }

    fn room(&self) -> usize {
        self.limits
            .output
            .saturating_sub(self.stdout.kept.len())
            .saturating_sub(self.stderr.kept.len())
    }

    fn awaited(&self, ended: &OwnedFd, exited: bool) -> Result<(), Stopped> {
        let remaining = self
            .limits
            .deadline
            .saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(Stopped::TimedOut);
        }
        let mut watched = Vec::with_capacity(4);
        if let Some(writer) = &self.input.writer {
            watched.push(PollFd::new(writer.as_fd(), PollFlags::POLLOUT));
        }
        if let Some(reader) = &self.stdout.reader {
            watched.push(PollFd::new(reader.as_fd(), PollFlags::POLLIN));
        }
        if let Some(reader) = &self.stderr.reader {
            watched.push(PollFd::new(reader.as_fd(), PollFlags::POLLIN));
        }
        if !exited {
            watched.push(PollFd::new(ended.as_fd(), PollFlags::POLLIN));
        }
        // The wait ends no later than the millisecond after the deadline.
        let timeout = i32::try_from(remaining.as_millis().saturating_add(1))
            .ok()
            .and_then(|milliseconds| PollTimeout::try_from(milliseconds).ok())
            .unwrap_or(PollTimeout::MAX);
        match poll(&mut watched, timeout) {
            // A wait a signal cut short is an event as any other: the pipes
            // are read again and the deadline looked at.
            Ok(_) | Err(Errno::EINTR) => Ok(()),
            Err(errno) => Err(errno.into()),
        }
    }

    fn terminate(&mut self) {
        if let Ok(group) = i32::try_from(self.child.id()) {
            let _ = killpg(Pid::from_raw(group), Signal::SIGKILL);
        }
        let _ = self.child.wait();
    }
}
