//! The translator's sockets.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};

use datom_codec::{Composing, Datomizable};
use nexus::{Asking, Rejection, Restoring, Saying, Serving, Socket, Telling, Unobserved};
use signal::{FrameCapacity, FrameReading, Restorable, Signal, Signalizable};

use crate::{Emittable, Reading, Untranslated, Writing};

pub trait Translating {
    /// The socket: a CLI's datom is an input of the Nexus, the Nexus's signal
    /// an emission. They are told apart by the first byte: a signal opens with
    /// its length, never so great that this byte is not 0, and no text has a 0.
    fn translate<Input, Output, Emission>(&self, nexus: &Socket) -> !
    where
        Input: Composing + Signalizable,
        Output: Datomizable,
        Signal<Output>: Restorable<Output>,
        Emission: Emittable,
        Signal<Emission>: Restorable<Emission>,
        Result<Emission::Outcome, Unobserved>: Signalizable;

    /// A socket that only datoms come on: the meta socket, asking the Nexus,
    /// or the tuning socket, asking the translator itself.
    fn converse<Input, Output>(
        &self,
        answer: impl Fn(&Input) -> Result<Output, Unobserved> + Sync,
    ) -> !
    where
        Input: Composing,
        Output: Datomizable;
}

impl Translating for UnixListener {
    fn translate<Input, Output, Emission>(&self, nexus: &Socket) -> !
    where
        Input: Composing + Signalizable,
        Output: Datomizable,
        Signal<Output>: Restorable<Output>,
        Emission: Emittable,
        Signal<Emission>: Restorable<Emission>,
        Result<Emission::Outcome, Unobserved>: Signalizable,
    {
        self.each(|connection| {
            let mut coming = BufReader::new(&connection);
            if matches!(coming.fill_buf(), Ok([0, ..])) {
                coming.emit::<Emission>(&connection);
            } else {
                coming.reply(&connection, |input: &Input| -> Result<Output, _> {
                    input.ask(nexus)
                });
            }
        })
    }

    fn converse<Input, Output>(
        &self,
        answer: impl Fn(&Input) -> Result<Output, Unobserved> + Sync,
    ) -> !
    where
        Input: Composing,
        Output: Datomizable,
    {
        self.each(|connection| BufReader::new(&connection).reply(&connection, &answer))
    }
}

/// What comes on one connection, answered on it.
trait Answering {
    fn emit<Emission>(&mut self, connection: &UnixStream)
    where
        Emission: Emittable,
        Signal<Emission>: Restorable<Emission>,
        Result<Emission::Outcome, Unobserved>: Signalizable;

    fn reply<Input: Composing, Output: Datomizable>(
        &mut self,
        connection: &UnixStream,
        answer: impl Fn(&Input) -> Result<Output, Unobserved>,
    );
}

impl<Coming: Read> Answering for Coming {
    fn emit<Emission>(&mut self, mut connection: &UnixStream)
    where
        Emission: Emittable,
        Signal<Emission>: Restorable<Emission>,
        Result<Emission::Outcome, Unobserved>: Signalizable,
    {
        let outcome = match self.read_frame(FrameCapacity::default()) {
            Ok(frame) => match frame.restored::<Emission>() {
                Ok(emission) => emission.emit(),
                Err(_) => Err(Unobserved::Rejection(Rejection::Undecodable)),
            },
            Err(error) => return eprintln!("no emission came: {error}"),
        };
        connection.tell(&outcome).said("an outcome");
    }

    fn reply<Input: Composing, Output: Datomizable>(
        &mut self,
        mut connection: &UnixStream,
        answer: impl Fn(&Input) -> Result<Output, Unobserved>,
    ) {
        let mut text = String::new();
        if let Err(error) = self.read_to_string(&mut text) {
            return eprintln!("no datom came: {error}");
        }
        let reply = match text.typed::<Input>() {
            Ok(input) => match answer(&input) {
                Ok(output) => output.datom(),
                Err(unobserved) => Untranslated::NexusUnobserved(unobserved).datom(),
            },
            Err(error) => Untranslated::Unreadable(error).datom(),
        };
        writeln!(connection, "{reply}").said("a reply");
    }
}
