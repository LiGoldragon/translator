//! `paste-emit <emission>`: says one emission in signal, as the Listener would, and prints its outcome.

use nexus::Unobserved;
use paste::emission::{Emission, Outcome};
use std::io;
use translator::Worded;
use translator_contract::{CLASSIC_STOCK_LIMITS, Dialing, TRANSLATOR};

fn main() -> io::Result<()> {
    let datom = std::env::args()
        .nth(1)
        .ok_or_else(|| io::Error::other("paste-emit <emission>"))?;
    let emission = Emission::read(&datom).map_err(|error| io::Error::other(error.word()))?;
    println!(
        "{}",
        TRANSLATOR
            .with_limits(CLASSIC_STOCK_LIMITS)
            .ask::<Result<Outcome, Unobserved>>(&emission)
            .flatten()
            .word()
    );
    Ok(())
}
