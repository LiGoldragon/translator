//! Text into a type, and a type into text: by the type alone.

use datom_codec::{Actualizing, Budget, Composing, Datomizable, Error, Potential};
use protos::{Protosizable, ReaderBudget, Textualizable};
use signal::{MAXIMUM_SIGNAL_BYTES, MAXIMUM_SIGNAL_DEPTH};

pub trait Reading {
    fn typed<T: Composing>(&self) -> Result<T, Error>;
}

impl Reading for str {
    /// Bounded as a signal is, which it is to become.
    fn typed<T: Composing>(&self) -> Result<T, Error> {
        let mut budget = Budget {
            remaining: MAXIMUM_SIGNAL_BYTES as i64,
            reader: ReaderBudget::try_from(MAXIMUM_SIGNAL_BYTES).expect("it is far within"),
            depth: 0,
            maximum_depth: MAXIMUM_SIGNAL_DEPTH as i64,
        };
        Potential::<T>::from(self).actualize(&mut budget)
    }
}

pub trait Writing {
    fn datom(&self) -> String;
}

impl<T: Datomizable> Writing for T {
    fn datom(&self) -> String {
        self.datomize(Vec::new()).protosize().textualize()
    }
}
