//! What every translator is, but for its emissions: text read and written,
//! its tuning, and a program called.

mod call;

pub use call::Calling;

use protos::{Composable, Datomizable};
use signal::{Restorable, Signal, Signalizable};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use translator_contract::nexus::{Rejection, Unobserved};
use translator_contract::{Archive, Dialing, Emittable, PROGRAMS, Resting, Socket, Speaking};

/// What a translator does with one connection to a socket of its own.
pub trait Translating {
    /// Whether a signal comes, and not a datom: a signal opens with its
    /// length, whose first byte is 0, and no datom opens with that byte.
    fn brings_signal(&self) -> io::Result<bool>;
    /// Reads an input, a datom; asks the Nexus; writes its output, a datom.
    fn carry<I, O>(self, nexus: &Socket) -> io::Result<()>
    where
        I: Composable + Signalizable,
        O: Datomizable,
        Signal<O>: Restorable<O>;
    /// Reads an emission, a signal; emits it; writes its outcome, a signal.
    fn emit<E>(self) -> io::Result<()>
    where
        E: Emittable,
        Signal<E>: Restorable<E>,
        Result<E::Outcome, Unobserved>: Signalizable;
    /// Reads the programs, a datom; keeps them; writes them back.
    fn tune<P: Composable + Datomizable + Signalizable>(self) -> io::Result<()>;
}

impl Translating for UnixStream {
    fn brings_signal(&self) -> io::Result<bool> {
        let mut first = [1];
        rustix::net::recv(self, &mut first, rustix::net::RecvFlags::PEEK)?;
        Ok(first == [0])
    }

    fn carry<I, O>(mut self, nexus: &Socket) -> io::Result<()>
    where
        I: Composable + Signalizable,
        O: Datomizable,
        Signal<O>: Restorable<O>,
    {
        let mut text = String::new();
        self.read_to_string(&mut text)?;
        let answer = match I::read(&text) {
            Ok(input) => nexus
                .ask::<O>(&input)
                .map_or_else(|unobserved| unobserved.datom(), |output| output.datom()),
            Err(error) => error.problem.datom(),
        };
        self.write_all(answer.as_bytes())
    }

    fn emit<E>(mut self) -> io::Result<()>
    where
        E: Emittable,
        Signal<E>: Restorable<E>,
        Result<E::Outcome, Unobserved>: Signalizable,
    {
        let outcome = match self.hear::<E>() {
            Ok(emission) => emission.emit(),
            Err(_) => Err(Unobserved::Rejection(Rejection::Undecodable)),
        };
        self.say(&outcome)
    }

    fn tune<P: Composable + Datomizable + Signalizable>(mut self) -> io::Result<()> {
        let mut text = String::new();
        self.read_to_string(&mut text)?;
        let answer = match P::read(&text) {
            Ok(programs) => {
                PROGRAMS.write(&programs)?;
                programs.datom()
            }
            Err(error) => error.problem.datom(),
        };
        self.write_all(answer.as_bytes())
    }
}

/// An archive made from a datom, once, before the start.
pub trait Compiling {
    fn compile<T: Composable + Signalizable>(&self, datom: &str) -> io::Result<()>;
}

impl Compiling for Archive {
    fn compile<T: Composable + Signalizable>(&self, datom: &str) -> io::Result<()> {
        let held = T::read(&fs::read_to_string(datom)?)
            .map_err(|error| io::Error::other(error.problem.datom()))?;
        File::create_new(self.0)?;
        self.write(&held)
    }
}
