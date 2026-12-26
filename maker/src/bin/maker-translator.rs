//! The translator, beside the Nexus.

use maker::emission::Emission;
use maker::translator::Programs;
use maker::{maker as public, meta};
use std::io;
use translator::Translating;
use translator_contract::{
    NEXUS, NEXUS_META, PROGRAMS, Resting, Serving, TRANSLATOR, TRANSLATOR_META, TUNING,
};

fn main() -> io::Result<()> {
    PROGRAMS.read::<Programs>()?;
    TUNING.serve(|stream| stream.tune::<Programs>())?;
    TRANSLATOR_META.serve(|stream| stream.carry::<meta::Input, meta::Output>(&NEXUS_META))?;
    TRANSLATOR
        .serve(|stream| match stream.brings_signal()? {
            true => stream.emit::<Emission>(),
            false => stream.carry::<public::Input, public::Output>(&NEXUS),
        })?
        .join()
        .map_err(|_| io::Error::other("translator"))
}
