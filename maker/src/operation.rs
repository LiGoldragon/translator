//! What the Nexus does: a Make becomes a Generate, and what was generated a
//! Making; a Configure becomes a value of the Matrix.

use crate::{
    emission::{Emission, Generate_Data, Generation_Data, Outcome},
    maker, matrix, meta,
};
use std::sync::{Mutex, MutexGuard, PoisonError};
use translator::{Emitting, Kept, Socket};

/// The Nexus as it runs: its Matrix, and the socket its emissions go to.
pub struct Maker {
    pub matrix: Mutex<matrix::Kept>,
    pub translator: Socket,
}

/// The Matrix, held by one operation at a time.
pub trait Remembering {
    fn remembered(&self) -> MutexGuard<'_, matrix::Kept>;
}

impl Remembering for Maker {
    fn remembered(&self) -> MutexGuard<'_, matrix::Kept> {
        self.matrix.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The Matrix keeps no more Makings than MakingsKept: the oldest go.
pub trait Trimming {
    fn trim(&mut self);
}

impl Trimming for matrix::Kept {
    fn trim(&mut self) {
        let kept = usize::try_from(self.makings_kept.0).unwrap_or_default();
        let excess = self.makings.0.len().saturating_sub(kept);
        self.makings.0.drain(..excess);
    }
}

impl maker::Answering for Maker {
    fn make(&self, make: &maker::Make_Data) -> Result<maker::CodeDirectory, maker::Output> {
        let generate = Emission::Generate(Generate_Data {
            design_directory: make.design_directory.clone(),
            timeout: self.remembered().generate_timeout.0,
        });
        let code = match self.translator.emit::<Emission, Outcome>(&generate) {
            Ok(Outcome::Generation(Generation_Data::CodeDirectory(code))) => code,
            Ok(Outcome::Generation(Generation_Data::Unmade(unmade))) => {
                return Err(maker::Output::Unmade(unmade));
            }
            Err(unobserved) => return Err(maker::Output::Unobserved(unobserved)),
        };
        let mut matrix = self.remembered();
        matrix.makings.0.push(matrix::Making {
            nexus_name: make.nexus_name.clone(),
            design_directory: make.design_directory.clone(),
            code_directory: code.clone(),
        });
        matrix.trim();
        match matrix.keep() {
            Ok(()) => Ok(code),
            Err(_) => Err(maker::Output::Unkept(code)),
        }
    }
}

impl meta::Answering for Maker {
    fn configure(&self, setting: &meta::Setting) -> Result<meta::Setting, meta::Output> {
        let mut matrix = self.remembered();
        match setting {
            meta::Setting::MakingsKept(kept) => matrix.makings_kept = *kept,
            meta::Setting::GenerateTimeout(timeout) => matrix.generate_timeout = timeout.clone(),
        }
        matrix.trim();
        match matrix.keep() {
            Ok(()) => Ok(setting.clone()),
            Err(_) => Err(meta::Output::Unkept),
        }
    }
}
