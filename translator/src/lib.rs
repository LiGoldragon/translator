//! What every translator is, but for its emissions: text read and written,
//! its tuning, and a program called.

mod call;

pub use call::Calling;

use datom_codec::{
    Actualizing, Branchable, Budget, Composing, Datomizable, Error, Path, Potential,
};
use nexus::{Rejection, Unobserved};
use protos::{Compactable, Protosizable, ReaderBudget};
use signal::{Restorable, Signal, Signalizable};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use translator_contract::{Archive, Dialing, Emittable, PROGRAMS, Resting, Socket, Speaking};

/// A typed value, as text. Its type alone shapes it.
pub trait Worded: Sized {
    fn read(text: &str) -> Result<Self, Error>;
    fn word(&self) -> String;
}

impl<T: Composing + Datomizable> Worded for T {
    /// A datom has no more nodes than bytes, and nests no deeper: its own
    /// length is the budget it is read within.
    fn read(text: &str) -> Result<Self, Error> {
        let length = text.len();
        let mut budget = Budget {
            remaining: length as _,
            reader: ReaderBudget::try_from(length).expect("a text's length"),
            depth: 0,
            maximum_depth: length as _,
        };
        Potential::from(text).actualize(&mut budget)
    }

    fn word(&self) -> String {
        self.datomize(Path::root()).protosize().compact()
    }
}

/// What a translator does with one connection to a socket of its own.
pub trait Translating {
    /// Whether a signal comes, and not a datom: a signal opens with its
    /// length, whose first byte is 0, and no datom opens with that byte.
    fn brings_signal(&self) -> io::Result<bool>;
    /// Reads an input, a datom; asks the Nexus; writes its output, a datom.
    fn carry<I, O>(self, nexus: &Socket) -> io::Result<()>
    where
        I: Worded + Signalizable,
        O: Worded,
        Signal<O>: Restorable<O>;
    /// Reads an emission, a signal; emits it; writes its outcome, a signal.
    fn emit<E>(self) -> io::Result<()>
    where
        E: Emittable,
        Signal<E>: Restorable<E>,
        Result<E::Outcome, nexus::Unobserved>: Signalizable;
    /// Reads the programs, a datom; keeps them; writes them back.
    fn tune<P: Worded + Signalizable>(self) -> io::Result<()>;
}

impl Translating for UnixStream {
    fn brings_signal(&self) -> io::Result<bool> {
        let mut first = [1];
        rustix::net::recv(self, &mut first, rustix::net::RecvFlags::PEEK)?;
        Ok(first == [0])
    }

    fn carry<I, O>(mut self, nexus: &Socket) -> io::Result<()>
    where
        I: Worded + Signalizable,
        O: Worded,
        Signal<O>: Restorable<O>,
    {
        let mut text = String::new();
        self.read_to_string(&mut text)?;
        let answer = match I::read(&text) {
            Ok(input) => nexus
                .ask::<O>(&input)
                .map_or_else(|unobserved| unobserved.word(), |output| output.word()),
            Err(error) => error.word(),
        };
        self.write_all(answer.as_bytes())
    }

    fn emit<E>(mut self) -> io::Result<()>
    where
        E: Emittable,
        Signal<E>: Restorable<E>,
        Result<E::Outcome, nexus::Unobserved>: Signalizable,
    {
        let outcome = match self.hear::<E>() {
            Ok(emission) => emission.emit(),
            Err(_) => Err(Unobserved::Rejection(Rejection::Undecodable)),
        };
        self.say(&outcome)
    }

    fn tune<P: Worded + Signalizable>(mut self) -> io::Result<()> {
        let mut text = String::new();
        self.read_to_string(&mut text)?;
        let answer = match P::read(&text) {
            Ok(programs) => {
                PROGRAMS.write(&programs)?;
                programs.word()
            }
            Err(error) => error.word(),
        };
        self.write_all(answer.as_bytes())
    }
}

/// An archive made from a datom, once, before the start.
pub trait Compiling {
    fn compile<T: Worded + Signalizable>(&self, datom: &str) -> io::Result<()>;
}

impl Compiling for Archive {
    fn compile<T: Worded + Signalizable>(&self, datom: &str) -> io::Result<()> {
        let held =
            T::read(&fs::read_to_string(datom)?).map_err(|error| io::Error::other(error.word()))?;
        File::create_new(self.0)?;
        self.write(&held)
    }
}
