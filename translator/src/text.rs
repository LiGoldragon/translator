//! Text: a datom read as a typed value, a typed value written as a datom, and
//! the sockets that speak it.

use crate::{
    Asking, DepthLimit, Kept, Message, NodeLimit, Restored, Socket, TextBudget, TextServing, Tuned,
    Unasked, Unsent,
};
use datom_codec::{Actualizing, Budget, Composing, Datomizable, Potential};
use protos::{Protosizable, Textualizable};
use signal::Signalizable;
use std::{
    io,
    process::ExitCode,
    sync::{Mutex, PoisonError},
    thread::JoinHandle,
};

/// A value read from a datom, within a budget.
pub trait Reading: Sized {
    fn read_text(text: &str, budget: &TextBudget) -> Result<Self, Message>;
}

impl<T: Composing> Reading for T {
    fn read_text(text: &str, budget: &TextBudget) -> Result<Self, Message> {
        let nodes = usize::try_from(budget.node_limit.0).unwrap_or_default();
        let mut budget = Budget {
            remaining: budget.node_limit.0,
            reader: protos::ReaderBudget::try_from(nodes)
                .map_err(|error| Message(format!("{error:?}")))?,
            depth: 0,
            maximum_depth: budget.depth_limit.0,
        };
        Potential::<T>::from(text)
            .actualize(&mut budget)
            .map_err(|error| Message(format!("{error:?}")))
    }
}

/// A value written as a datom.
pub trait Writing {
    fn write_text(&self) -> String;
}

impl<T: Datomizable> Writing for T {
    fn write_text(&self) -> String {
        self.datomize(Vec::new()).protosize().textualize()
    }
}

/// The translator's text sockets.
pub trait Translating {
    /// A socket of the Nexus, in datom: each input is read within the
    /// translator's budget, asked of the Nexus in signal, and its output
    /// written back as a datom.
    fn serve_translating<M, I, O>(&self, nexus: Socket) -> io::Result<JoinHandle<()>>
    where
        M: Tuned + 'static,
        I: Reading + Signalizable + 'static,
        O: Restored + Writing + 'static;

    /// The translator's own socket: each input is read within its budget and
    /// answered from its Matrix as it stands, one at a time, so that what one
    /// tuning keeps another does not write over.
    fn serve_tuning<M, I, O, A>(&self, answer: A) -> io::Result<JoinHandle<()>>
    where
        M: Tuned + 'static,
        I: Reading + 'static,
        O: Writing + 'static,
        A: Fn(&M, I) -> O + Send + Sync + 'static;
}

impl Translating for Socket {
    fn serve_translating<M, I, O>(&self, nexus: Socket) -> io::Result<JoinHandle<()>>
    where
        M: Tuned + 'static,
        I: Reading + Signalizable + 'static,
        O: Restored + Writing + 'static,
    {
        self.serve_text(move |text| {
            let Ok(tuning) = M::read() else {
                return Unsent::Untuned.write_text();
            };
            let input = match I::read_text(text, &tuning.text_budget()) {
                Ok(input) => input,
                Err(message) => return Unsent::Unread(message).write_text(),
            };
            match nexus.ask::<I, O>(&input) {
                Ok(output) => output.write_text(),
                Err(Unasked::Unreached) => Unsent::Unreached.write_text(),
                Err(Unasked::Unanswered) => Unsent::Unanswered.write_text(),
            }
        })
    }

    fn serve_tuning<M, I, O, A>(&self, answer: A) -> io::Result<JoinHandle<()>>
    where
        M: Tuned + 'static,
        I: Reading + 'static,
        O: Writing + 'static,
        A: Fn(&M, I) -> O + Send + Sync + 'static,
    {
        let alone = Mutex::new(());
        self.serve_text(move |text| {
            let _alone = alone.lock().unwrap_or_else(PoisonError::into_inner);
            let Ok(tuning) = M::read() else {
                return Unsent::Untuned.write_text();
            };
            match I::read_text(text, &tuning.text_budget()) {
                Ok(input) => answer(&tuning, input).write_text(),
                Err(message) => Unsent::Unread(message).write_text(),
            }
        })
    }
}

/// A Matrix compiled from a datom before the start: the one argument is read
/// as the value and kept in its file. A datom has no more nodes, and nests no
/// deeper, than it has bytes, so its own length bounds its reading.
pub trait Compiling: Kept + Reading {
    fn compile() -> ExitCode {
        let mut arguments = std::env::args().skip(1);
        let (Some(datom), None) = (arguments.next(), arguments.next()) else {
            eprintln!("one argument: a datom");
            return ExitCode::from(2);
        };
        let length = i64::try_from(datom.len()).unwrap_or(i64::MAX);
        let budget = TextBudget {
            node_limit: NodeLimit(length),
            depth_limit: DepthLimit(length),
        };
        match Self::read_text(&datom, &budget) {
            Ok(value) => match value.keep() {
                Ok(()) => {
                    println!("{}", Self::file().display());
                    ExitCode::SUCCESS
                }
                Err(unkept) => {
                    eprintln!("{}: {unkept:?}", Self::file().display());
                    ExitCode::FAILURE
                }
            },
            Err(message) => {
                eprintln!("{}", message.0);
                ExitCode::FAILURE
            }
        }
    }
}

impl<T: Kept + Reading> Compiling for T {}
