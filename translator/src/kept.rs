//! Signal at rest: a Matrix is one signal file in the place, read whole and
//! kept whole.

use crate::{OutputLimit, Restored, TextBudget};
use signal::{ByteViewable, Signalizable};
use std::{io, path::PathBuf};

/// Why a Matrix was not read or not kept.
#[derive(Debug)]
pub enum Unkept {
    Unread(io::Error),
    Unrestored,
    Unsignalized,
    Unwritten(io::Error),
}

/// A value kept in a signal file of its own.
pub trait Kept: Sized + Signalizable + Restored {
    /// Where it is kept.
    fn file() -> PathBuf;

    /// The value as the file holds it now.
    fn read() -> Result<Self, Unkept> {
        let bytes = std::fs::read(Self::file()).map_err(Unkept::Unread)?;
        Self::restored(bytes).map_err(|_| Unkept::Unrestored)
    }

    /// Writes the value beside its file, then puts it in the file's place.
    fn keep(&self) -> Result<(), Unkept> {
        let signal = self.signalize().map_err(|_| Unkept::Unsignalized)?;
        let next = Self::file().with_extension("next");
        std::fs::write(&next, signal.bytes())
            .and_then(|()| std::fs::rename(&next, Self::file()))
            .map_err(Unkept::Unwritten)
    }
}

/// What every translator's own Matrix holds beside its programs.
pub trait Tuned: Kept {
    fn output_limit(&self) -> OutputLimit;
    fn text_budget(&self) -> TextBudget;
}
