//! The translator, beside the Nexus.

use maker::emission::Emission;
use maker::translator::Programs;
use maker::{maker as public, meta};
use std::io;
use translator::Translating;
use translator_contract::{
    CLASSIC_STOCK_LIMITS, NEXUS, NEXUS_META, Serving, TRANSLATOR, TRANSLATOR_META, TUNING,
};

fn main() -> io::Result<()> {
    TUNING
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(|stream| stream.tune::<Programs>())?;
    TRANSLATOR_META
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(|stream| stream.carry::<meta::Input, meta::Output>(&NEXUS_META))?;
    TRANSLATOR
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(|stream| match stream.brings_signal()? {
            true => stream.emit::<Emission>(),
            false => stream.carry::<public::Input, public::Output>(&NEXUS),
        })?
        .join()
        .map_err(|_| io::Error::other("translator"))
}
