//! The translator of a paste. No Nexus is beside it here: `paste-emit` stands for one.

use paste::emission::Emission;
use paste::translator::Programs;
use std::io;
use translator::Translating;
use translator_contract::{PROGRAMS, Resting, Serving, TRANSLATOR, TUNING};

fn main() -> io::Result<()> {
    PROGRAMS.read::<Programs>()?;
    TUNING.serve(|stream| stream.tune::<Programs>())?;
    TRANSLATOR
        .serve(|stream| stream.emit::<Emission>())?
        .join()
        .map_err(|_| io::Error::other("translator"))
}
