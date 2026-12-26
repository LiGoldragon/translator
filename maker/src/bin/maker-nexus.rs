//! The Nexus: signal alone.

use maker::maker::{Answerable as _, CodeDirectory, Input, Make, Output};
use maker::maker::{Emission, Generate, Generation, Maker, Making, Outcome};
use maker::maker_meta::{self as meta, Answerable as _, MakingsKept};
use maker::nexus::Unobserved;
use std::io;
use std::sync::{Arc, Mutex};
use translator_contract::{
    Dialing, MATRIX, NEXUS, NEXUS_META, Resting, Serving, Speaking, TRANSLATOR,
};

struct Nexus(Mutex<Maker>);

trait Holding {
    /// A change, written to the Matrix before it is held.
    fn hold(&self, change: impl FnOnce(&mut Maker)) -> io::Result<()>;
}

impl Holding for Nexus {
    fn hold(&self, change: impl FnOnce(&mut Maker)) -> io::Result<()> {
        let mut held = self.0.lock().expect("the Matrix");
        let mut next = held.clone();
        change(&mut next);
        let kept = usize::try_from(next.makings_kept.0).map_err(io::Error::other)?;
        let past = next.makings.0.len().saturating_sub(kept);
        next.makings.0.drain(..past);
        MATRIX.write(&next)?;
        *held = next;
        Ok(())
    }
}

impl maker::maker::Answering for Nexus {
    fn make(&self, make: &Make) -> Result<CodeDirectory, Output> {
        let emission = Emission::Generate(Generate(make.design_directory.clone()));
        let Outcome::Generation(generation) = TRANSLATOR
            .ask::<Result<Outcome, Unobserved>>(&emission)
            .flatten()
            .map_err(Output::Unobserved)?;
        let code = match generation {
            Generation::CodeDirectory(code) => code,
            Generation::Unmade(unmade) => return Err(Output::Unmade(unmade)),
        };
        let making = Making {
            nexus_name: make.nexus_name.clone(),
            design_directory: make.design_directory.clone(),
            code_directory: code.clone(),
        };
        self.hold(|maker| maker.makings.0.push(making))
            .map_err(|_| Output::Unobserved(Unobserved::Unanswered))?;
        Ok(code)
    }
}

impl meta::Answering for Nexus {
    fn configure(&self, kept: &MakingsKept) -> Result<(), meta::Output> {
        self.hold(|maker| maker.makings_kept = kept.clone())
            .map_err(|_| meta::Output::Unkept)
    }
}

fn main() -> io::Result<()> {
    let nexus = Arc::new(Nexus(Mutex::new(MATRIX.read()?)));
    let by_meta = nexus.clone();
    NEXUS_META.serve(move |mut stream| {
        let input: meta::Input = stream.hear()?;
        stream.say(&input.answer(&*by_meta))
    })?;
    NEXUS
        .serve(move |mut stream| {
            let input: Input = stream.hear()?;
            stream.say(&input.answer(&*nexus))
        })?
        .join()
        .map_err(|_| io::Error::other("nexus"))
}
