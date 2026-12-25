//! `nexus-configure '<datom>'`: compiles a place written in datom into the
//! place file every Nexus reads before any socket opens.
//!
//! ```sh
//! nexus-configure '{ place.datom flow-nexus.signal }'
//! ```
//!
//! It answers one datom: `SignalFile.<signal file>` (exit 0), or `PlaceFileRefusal.`
//! with the file at fault and why (exit 2).

use datom_codec::Budget;
use std::process::ExitCode;
use translator::place_file::CompilesPlace;
use translator::placement::{Compilation, Configured};

/// The one argument, read as what nexus-configure takes.
trait ReadsArguments {
    const USAGE: &'static str = "usage: nexus-configure '{ «datom file» «signal file» }'";
    fn compilation(&self) -> Result<Compilation, String>;
}

impl ReadsArguments for [String] {
    fn compilation(&self) -> Result<Compilation, String> {
        let [argument] = self else {
            return Err(Self::USAGE.into());
        };
        let mut budget = Budget {
            remaining: 65_536,
            reader: protos::ReaderBudget::try_from(65_536).expect("a constant reader budget"),
            depth: 0,
            maximum_depth: 64,
        };
        translator::decode::<Compilation>(argument, &mut budget)
            .map_err(|error| format!("{}: {error:?}", Self::USAGE))
    }
}

fn main() -> ExitCode {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let compilation = match arguments.compilation() {
        Ok(compilation) => compilation,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    let configured = compilation.compile();
    println!("{}", translator::encode(&configured));
    match configured {
        Configured::SignalFile(_) => ExitCode::SUCCESS,
        Configured::PlaceFileRefusal(_) => ExitCode::from(2),
    }
}
