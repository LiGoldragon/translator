//! The translator, beside the Nexus.

use maker::maker::{Emission, Input, Output};
use maker::maker_meta as meta;
use maker::maker_translator::Programs;
use std::io;
use translator::Translating;
use translator_contract::{NEXUS, NEXUS_META, Serving, TRANSLATOR, TRANSLATOR_META, TUNING};

fn main() -> io::Result<()> {
    TUNING.serve(|stream| stream.tune::<Programs>())?;
    TRANSLATOR_META.serve(|stream| stream.carry::<meta::Input, meta::Output>(&NEXUS_META))?;
    TRANSLATOR
        .serve(|stream| match stream.brings_signal()? {
            true => stream.emit::<Emission>(),
            false => stream.carry::<Input, Output>(&NEXUS),
        })?
        .join()
        .map_err(|_| io::Error::other("translator"))
}
