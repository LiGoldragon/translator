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
use std::io;
use translator_contract::{
    Archive, Connection, Dialing, Emittable, PROGRAMS, Resting, Socket, Speaking, TextLimits,
};

/// A typed value, as text. Its type alone shapes it.
pub trait Worded: Sized {
    fn read(text: &str) -> Result<Self, Error>;
    fn read_within(text: &str, limits: TextLimits) -> Result<Self, Error>;
    fn word(&self) -> String;
}

impl<T: Composing + Datomizable> Worded for T {
    /// A datom has no more nodes than bytes, and nests no deeper: its own
    /// length is the budget it is read within.
    fn read(text: &str) -> Result<Self, Error> {
        let length = text.len();
        Self::read_within(
            text,
            TextLimits {
                node_limit: length,
                depth_limit: length,
            },
        )
    }

    fn read_within(text: &str, limits: TextLimits) -> Result<Self, Error> {
        let mut budget = Budget {
            remaining: limits.node_limit as _,
            reader: ReaderBudget::try_from(limits.node_limit).expect("a text node limit"),
            depth: 0,
            maximum_depth: limits.depth_limit as _,
        };
        Potential::from(text).actualize(&mut budget)
    }

    fn word(&self) -> String {
        self.datomize(Path::root()).protosize().compact()
    }
}

/// What a translator does with one connection to a socket of its own.
pub trait Translating {
    /// Reads the text request or writes the existing text-lane rejection.
    fn read_request<I: Worded>(&self) -> io::Result<Result<I, Error>>;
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

impl Translating for Connection {
    fn read_request<I: Worded>(&self) -> io::Result<Result<I, Error>> {
        let text = self.read_text().inspect_err(|error| {
            if !matches!(
                error.kind(),
                io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
            ) {
                let _ = self.write_text(&Unobserved::Rejection(Rejection::Unadmitted).word());
            }
        })?;
        Ok(I::read_within(&text, self.text_limits()))
    }

    fn carry<I, O>(self, nexus: &Socket) -> io::Result<()>
    where
        I: Worded + Signalizable,
        O: Worded,
        Signal<O>: Restorable<O>,
    {
        let answer = match self.read_request::<I>()? {
            Ok(input) => nexus
                .with_limits(self.limits())
                .ask::<O>(&input)
                .map_or_else(|unobserved| unobserved.word(), |output| output.word()),
            Err(error) => error.word(),
        };
        self.write_text(&answer)
    }

    fn emit<E>(mut self) -> io::Result<()>
    where
        E: Emittable,
        Signal<E>: Restorable<E>,
        Result<E::Outcome, nexus::Unobserved>: Signalizable,
    {
        let outcome = match self.hear::<E>() {
            Ok(emission) => emission.emit(),
            Err(error) => {
                eprintln!("emission: {error}");
                let rejection = if error.kind() == io::ErrorKind::TimedOut {
                    Rejection::Unadmitted
                } else {
                    Rejection::Undecodable
                };
                Err(Unobserved::Rejection(rejection))
            }
        };
        self.say(&outcome)
    }

    fn tune<P: Worded + Signalizable>(self) -> io::Result<()> {
        let answer = match self.read_request::<P>()? {
            Ok(programs) => {
                PROGRAMS.write(&programs)?;
                programs.word()
            }
            Err(error) => error.word(),
        };
        self.write_text(&answer)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_nodes_and_depth_are_different_limits() {
        let text = "[ [ [ 1 2 ] ] ]";
        let ordinary = TextLimits {
            node_limit: 64,
            depth_limit: 8,
        };
        let shallow = TextLimits {
            depth_limit: 1,
            ..ordinary
        };
        let few = TextLimits {
            node_limit: 1,
            ..ordinary
        };
        assert!(Vec::<Vec<Vec<i64>>>::read_within(text, ordinary).is_ok());
        assert!(Vec::<Vec<Vec<i64>>>::read_within(text, shallow).is_err());
        assert!(Vec::<Vec<Vec<i64>>>::read_within(text, few).is_err());
    }
}
