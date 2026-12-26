//! What a Nexus and its translator share. A Nexus links this and no text.
//!
//! Every program of a Nexus runs in its place: the directory it is started
//! in. A [`Socket`] and an [`Archive`] are names in that directory.

#[path = "../code/nexus.rs"]
#[rustfmt::skip]
pub mod nexus;
#[path = "../code/translator.rs"]
#[rustfmt::skip]
pub mod translator;

pub use translator::*;

use nexus::Unobserved;
use signal::{
    ByteViewable, FrameCapacity, FrameReading, FrameWriting, Restorable, Signal, Signalizable,
};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::exit;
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
        let signal = said.signalize().map_err(io::Error::other)?;
        self.write_frame(&signal, FrameCapacity::default())
            .map_err(io::Error::other)
    }

    fn hear<T>(&mut self) -> io::Result<T>
    where
        Signal<T>: Restorable<T>,
    {
        let body = self
            .read_frame(FrameCapacity::default())
            .map_err(io::Error::other)?;
        Signal::from(body.bytes().to_vec())
            .restore()
            .map_err(io::Error::other)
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

/// One connection, one thing said on it, one answer.
pub trait Dialing {
    fn ask<O>(&self, said: &impl Signalizable) -> Result<O, Unobserved>
    where
        Signal<O>: Restorable<O>;
}

impl Dialing for Socket {
    fn ask<O>(&self, said: &impl Signalizable) -> Result<O, Unobserved>
    where
        Signal<O>: Restorable<O>,
    {
        let mut stream = UnixStream::connect(self.0).map_err(|_| Unobserved::Unsubmitted)?;
        stream
            .say(said)
            .and_then(|()| stream.hear())
            .map_err(|_| Unobserved::Unanswered)
    }
}

/// Each connection is answered on a thread of its own.
pub trait Serving {
    fn serve(
        &self,
        answer: impl Fn(UnixStream) -> io::Result<()> + Clone + Send + 'static,
    ) -> io::Result<JoinHandle<()>>;
}

impl Serving for Socket {
    fn serve(
        &self,
        answer: impl Fn(UnixStream) -> io::Result<()> + Clone + Send + 'static,
    ) -> io::Result<JoinHandle<()>> {
        let name = self.0;
        let listener = UnixListener::bind(name)?;
        Ok(thread::spawn(move || {
            loop {
                let (stream, _) = listener.accept().unwrap_or_else(|error| {
                    eprintln!("{name}: {error}");
                    exit(1)
                });
                let answer = answer.clone();
                thread::spawn(move || {
                    if let Err(error) = answer(stream) {
                        eprintln!("{name}: {error}");
                    }
                });
            }
        }))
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
