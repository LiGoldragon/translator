//! The Nexus: it reads its Matrix, a signal file compiled before the start,
//! and serves its two sockets in signal. It takes no argument and reads
//! nothing else.

use maker::{NAME, maker::Answerable as _, matrix::Kept, meta, operation::Maker};
use std::{process::ExitCode, sync::Arc, sync::Mutex};
use translator::{Kept as _, Placing, SignalServing};

fn main() -> ExitCode {
    let matrix = match Kept::read() {
        Ok(matrix) => matrix,
        Err(unkept) => {
            eprintln!("{}: {unkept:?}", Kept::file().display());
            return ExitCode::FAILURE;
        }
    };
    let nexus = Arc::new(Maker {
        matrix: Mutex::new(matrix),
        translator: NAME.emission_socket(),
    });
    let ordinary = {
        let nexus = nexus.clone();
        NAME.socket()
            .serve_signal(move |input: maker::maker::Input| input.answer(&*nexus))
    };
    let meta = NAME
        .meta_socket()
        .serve_signal(move |input: meta::Input| meta::Answerable::answer(&input, &*nexus));
    match (ordinary, meta) {
        (Ok(ordinary), Ok(meta)) => {
            let _ = ordinary.join();
            let _ = meta.join();
            ExitCode::SUCCESS
        }
        (ordinary, meta) => {
            eprintln!("{:?} {:?}", ordinary.err(), meta.err());
            ExitCode::FAILURE
        }
    }
}
