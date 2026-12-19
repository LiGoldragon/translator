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
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::fcntl::{FcntlArg, OFlag, fcntl};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

use nexus::{Rejection, Unobserved};

use signal::MAXIMUM_SIGNAL_BYTES;

use crate::generated::{Emittable, ProcessCall, StandardInput, Timeout};

/// What a called program returned: how it ended, and what it wrote.
#[derive(Debug)]
pub struct Returned {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Why no program ran.
#[derive(Debug)]
pub enum Unstarted {
    /// The timeout names no moment to end at.
    Timeout,
    /// The program did not start.
    Spawn(std::io::Error),
}

/// Why a program that ran, in part or whole, returned nothing. It was killed
/// with its whole group and reaped.
#[derive(Debug)]
pub enum Unfinished {
    /// A pipe could not be read, written or waited on.
    Pipe(std::io::Error),
    /// The program's end could not be waited on.
    Wait(std::io::Error),
    /// The deadline came first.
    Deadline,
    /// Both pipes together outgrew signal's own maximum.
    OutputLimit,
}

/// The outcome of one process call, by how far the call got.
#[derive(Debug)]
pub enum ProcessOutcome {
    /// The program ran and ended.
    Returned(Returned),
    /// No program ran.
    Unstarted(Unstarted),
    /// A program ran, in part or whole, and returned nothing.
    Unfinished(Unfinished),
}

/// A process call emitted: what the program returned, or how the call went
/// unobserved. A program that could not be run is
/// [`Rejection::Unadmitted`], nothing having been done; a program that ran
/// and returned nothing is [`Unobserved::Unanswered`], as it may have done
/// its work. What stopped it is told by [`ProcessCall::called`].
impl Emittable for ProcessCall {
    type Outcome = Returned;

    fn emit(&self) -> Result<Returned, Unobserved> {
        match self.called() {
            ProcessOutcome::Returned(returned) => Ok(returned),
            ProcessOutcome::Unstarted(_) => Err(Unobserved::Rejected(Rejection::Unadmitted)),
            ProcessOutcome::Unfinished(_) => Err(Unobserved::Unanswered),
        }
    }
}

impl ProcessCall {
    /// The call made, and how far it got: what the program returned, or
    /// what kept it from running or from returning.
    pub fn called(&self) -> ProcessOutcome {
        let Some(limits) = self.timeout.limits() else {
            return ProcessOutcome::Unstarted(Unstarted::Timeout);
        };
        let mut command = Command::new(&self.program.0);
        command
            .args(self.arguments.0.iter().map(|argument| &argument.0))
            .stdin(self.standard_input.opening())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => return ProcessOutcome::Unstarted(Unstarted::Spawn(error)),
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
            Ok(returned) => ProcessOutcome::Returned(returned),
            Err(unfinished) => ProcessOutcome::Unfinished(unfinished),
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
    /// The limits of a call beginning now: `None` when the timeout is not
    /// positive or reaches past what the clock can name.
    fn limits(&self) -> Option<Limits>;
}

impl Bounding for Timeout {
    fn limits(&self) -> Option<Limits> {
        let timeout = Duration::from_millis(u64::try_from(self.0).ok()?);
        if timeout.is_zero() {
            return None;
        }
        Some(Limits {
            deadline: Instant::now().checked_add(timeout)?,
            output: MAXIMUM_SIGNAL_BYTES,
        })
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
    fn unblocked(&self) -> Result<(), Unfinished>;
}

impl<End: AsFd> Unblocking for Option<End> {
    fn unblocked(&self) -> Result<(), Unfinished> {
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
    fn fed(&mut self) -> Result<(), Unfinished>;
}

impl Feeding for Feed<'_> {
    fn fed(&mut self) -> Result<(), Unfinished> {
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
                Err(error) => return Err(Unfinished::Pipe(error)),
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
    fn drained(&mut self, room: usize) -> Result<(), Unfinished>;
}

impl<Reader: Read + AsFd> Draining for Pipe<Reader> {
    fn drained(&mut self, room: usize) -> Result<(), Unfinished> {
        let Some(reader) = &mut self.reader else {
            return Ok(());
        };
        // One byte past the room tells a pipe that crossed it from one that
        // filled it.
        let within = u64::try_from(room).map_or(u64::MAX, |room| room.saturating_add(1));
        let held = self.kept.len();
        let read = reader.by_ref().take(within).read_to_end(&mut self.kept);
        if self.kept.len() - held > room {
            return Err(Unfinished::OutputLimit);
        }
        match read {
            Ok(_) => {
                self.reader = None;
                Ok(())
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(()),
            Err(error) => Err(Unfinished::Pipe(error)),
        }
    }
}

/// A pipe's own error, as the call's.
impl From<Errno> for Unfinished {
    fn from(errno: Errno) -> Self {
        Self::Pipe(errno.into())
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
    fn collected(self) -> Result<Returned, Unfinished>;

    /// Feeds the program its text and keeps what both pipes write until the
    /// program has ended and both have closed, waiting on each event in turn.
    /// Text the program has not taken by then is dropped.
    fn collect(&mut self) -> Result<Returned, Unfinished>;

    /// The bytes still to keep before both pipes together reach the limit.
    fn room(&self) -> usize;

    /// Waits for the next event: the open input able to take more or closed
    /// by the program, an open pipe with something to read or closed, or the
    /// program's end, `ended`, while it has not `exited`. The deadline
    /// reached is the error.
    fn awaited(&self, ended: &OwnedFd, exited: bool) -> Result<(), Unfinished>;

    /// Kills the program's whole group and reaps the program.
    fn terminate(&mut self);
}

impl Collecting for Running<'_> {
    fn collected(mut self) -> Result<Returned, Unfinished> {
        let collected = self.collect();
        if collected.is_err() {
            self.terminate();
        }
        collected
    }

    fn collect(&mut self) -> Result<Returned, Unfinished> {
        let ended = rustix::process::pidfd_open(
            rustix::process::Pid::from_child(&self.child),
            rustix::process::PidfdFlags::empty(),
        )
        .map_err(|errno| Unfinished::Wait(errno.into()))?;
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
                exited = self.child.try_wait().map_err(Unfinished::Wait)?;
            }
            if let Some(status) = exited
                && self.stdout.reader.is_none()
                && self.stderr.reader.is_none()
            {
                return Ok(Returned {
                    status,
                    stdout: std::mem::take(&mut self.stdout.kept),
                    stderr: std::mem::take(&mut self.stderr.kept),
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

    fn awaited(&self, ended: &OwnedFd, exited: bool) -> Result<(), Unfinished> {
        let remaining = self
            .limits
            .deadline
            .saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(Unfinished::Deadline);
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
