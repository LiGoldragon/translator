//! The translator of a paste. No Nexus is beside it here: `paste-emit` stands for one.

use paste::emission::Emission;
use paste::translator::Programs;
use std::io;
use translator::Translating;
use translator_contract::{CLASSIC_STOCK_LIMITS, Serving, TRANSLATOR, TUNING};

fn main() -> io::Result<()> {
    TUNING
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(|stream| stream.tune::<Programs>())?;
    TRANSLATOR
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(|stream| stream.emit::<Emission>())?
        .join()
        .map_err(|_| io::Error::other("translator"))
}
