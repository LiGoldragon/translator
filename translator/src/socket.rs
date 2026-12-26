//! Sockets: each connection is served on a thread of its own, and carries one
//! question and its answer.

use crate::Emittable;
use nexus::{Rejection, Unobserved};
use signal::{FrameCapacity, FrameReading, FrameWriting, Restorable, Signal, Signalizable};
use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    thread::JoinHandle,
};

/// A socket at a path in the place.
#[derive(Clone, Debug)]
pub struct Socket(pub PathBuf);

/// A value the bytes of a frame restore, validated.
pub trait Restored: Sized {
    fn restored(bytes: Vec<u8>) -> Result<Self, rkyv::rancor::Error>;
}

impl<T> Restored for T
where
    Signal<T>: Restorable<T>,
{
    fn restored(bytes: Vec<u8>) -> Result<Self, rkyv::rancor::Error> {
        Signal::<T>::from(bytes).restore()
    }
}

/// Why a frame did not cross a connection.
#[derive(Debug)]
pub enum Unframed {
    Unwritten,
    Unread,
    Unrestored,
}

/// Signal on a connection, a frame at a time.
pub trait Framed {
    fn send<T: Signalizable>(&mut self, value: &T) -> Result<(), Unframed>;
    fn receive<T: Restored>(&mut self) -> Result<T, Unframed>;
}

impl Framed for UnixStream {
    fn send<T: Signalizable>(&mut self, value: &T) -> Result<(), Unframed> {
        let signal = value.signalize().map_err(|_| Unframed::Unwritten)?;
        self.write_frame(&signal, FrameCapacity::default())
            .map_err(|_| Unframed::Unwritten)
    }
    fn receive<T: Restored>(&mut self) -> Result<T, Unframed> {
        let body = self
            .read_frame(FrameCapacity::default())
            .map_err(|_| Unframed::Unread)?;
        T::restored(body.into()).map_err(|_| Unframed::Unrestored)
    }
}

/// Binding a socket and serving what dials it.
pub trait Listening {
    /// Binds, and serves each connection on a thread of its own. A path that
    /// is taken is the error: nothing is removed to make room.
    fn listen<S>(&self, serve: S) -> io::Result<JoinHandle<()>>
    where
        S: Fn(UnixStream) + Send + Sync + 'static;
}

impl Listening for Socket {
    fn listen<S>(&self, serve: S) -> io::Result<JoinHandle<()>>
    where
        S: Fn(UnixStream) + Send + Sync + 'static,
    {
        let listener = UnixListener::bind(&self.0)?;
        let serve = Arc::new(serve);
        Ok(std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let serve = serve.clone();
                std::thread::spawn(move || serve(stream));
            }
        }))
    }
}

/// A signal socket, served: one frame in, one frame out.
pub trait SignalServing {
    fn serve_signal<I, O, A>(&self, answer: A) -> io::Result<JoinHandle<()>>
    where
        I: Restored + 'static,
        O: Signalizable + 'static,
        A: Fn(I) -> O + Send + Sync + 'static;
}

impl SignalServing for Socket {
    fn serve_signal<I, O, A>(&self, answer: A) -> io::Result<JoinHandle<()>>
    where
        I: Restored + 'static,
        O: Signalizable + 'static,
        A: Fn(I) -> O + Send + Sync + 'static,
    {
        self.listen(move |mut stream| {
            if let Ok(input) = stream.receive::<I>() {
                let _ = stream.send(&answer(input));
            }
        })
    }
}

/// Why a question in signal has no answer.
#[derive(Debug)]
pub enum Unasked {
    /// Nothing took it: nothing was done.
    Unreached,
    /// The connection closed before the answer: it may have been done.
    Unanswered,
}

/// A signal socket, dialed: one frame out, one frame in.
pub trait Asking {
    fn ask<I: Signalizable, O: Restored>(&self, input: &I) -> Result<O, Unasked>;
}

impl Asking for Socket {
    fn ask<I: Signalizable, O: Restored>(&self, input: &I) -> Result<O, Unasked> {
        let mut stream = UnixStream::connect(&self.0).map_err(|_| Unasked::Unreached)?;
        stream.send(input).map_err(|_| Unasked::Unanswered)?;
        stream.receive().map_err(|_| Unasked::Unanswered)
    }
}

/// The Nexus's end of an emission: it dials its translator's emission socket.
pub trait Emitting {
    fn emit<E, O>(&self, emission: &E) -> Result<O, Unobserved>
    where
        E: Signalizable,
        Result<O, Rejection>: Restored;
}

impl Emitting for Socket {
    fn emit<E, O>(&self, emission: &E) -> Result<O, Unobserved>
    where
        E: Signalizable,
        Result<O, Rejection>: Restored,
    {
        match self.ask::<E, Result<O, Rejection>>(emission) {
            Ok(Ok(outcome)) => Ok(outcome),
            Ok(Err(rejection)) => Err(Unobserved::Rejection(rejection)),
            Err(Unasked::Unreached) => Err(Unobserved::Unsubmitted),
            Err(Unasked::Unanswered) => Err(Unobserved::Unanswered),
        }
    }
}

/// The translator's end of an emission: each one is emitted, and its outcome
/// answered.
pub trait EmissionServing {
    fn serve_emitting<E>(&self) -> io::Result<JoinHandle<()>>
    where
        E: Emittable + Restored + 'static,
        E::Outcome: 'static,
        Result<E::Outcome, Rejection>: Signalizable;
}

impl EmissionServing for Socket {
    fn serve_emitting<E>(&self) -> io::Result<JoinHandle<()>>
    where
        E: Emittable + Restored + 'static,
        E::Outcome: 'static,
        Result<E::Outcome, Rejection>: Signalizable,
    {
        self.listen(|mut stream| {
            let answer: Result<E::Outcome, Rejection> = match stream.receive::<E>() {
                Ok(emission) => Ok(emission.emit()),
                Err(Unframed::Unrestored) => Err(Rejection::Undecodable),
                Err(_) => return,
            };
            let _ = stream.send(&answer);
        })
    }
}

/// A text socket, served: text in until its writer closes, one line out.
pub trait TextServing {
    fn serve_text<A>(&self, answer: A) -> io::Result<JoinHandle<()>>
    where
        A: Fn(&str) -> String + Send + Sync + 'static;
}

impl TextServing for Socket {
    fn serve_text<A>(&self, answer: A) -> io::Result<JoinHandle<()>>
    where
        A: Fn(&str) -> String + Send + Sync + 'static,
    {
        self.listen(move |mut stream| {
            let mut text = String::new();
            let read = stream.read_to_string(&mut text);
            if read.is_ok() {
                let _ = writeln!(stream, "{}", answer(text.trim()));
            }
        })
    }
}

/// A CLI: its one argument written to a text socket, the answer to standard
/// output. It holds a socket and no type.
pub trait Speaking {
    fn speak(&self) -> ExitCode;
}

impl Speaking for Socket {
    fn speak(&self) -> ExitCode {
        let mut arguments = std::env::args().skip(1);
        let (Some(datom), None) = (arguments.next(), arguments.next()) else {
            eprintln!("one argument: a datom");
            return ExitCode::from(2);
        };
        let answer = UnixStream::connect(&self.0).and_then(|mut stream| {
            stream.write_all(datom.as_bytes())?;
            stream.shutdown(Shutdown::Write)?;
            let mut answer = String::new();
            stream.read_to_string(&mut answer)?;
            Ok(answer)
        });
        match answer {
            Ok(answer) => {
                print!("{answer}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{}: {error}", self.0.display());
                ExitCode::FAILURE
            }
        }
    }
}
