//! The translator: a program beside the Nexus. It reads its own Matrix, a
//! signal file compiled before the start, and serves its four sockets.

use maker::{NAME, emission::Emission, maker as ordinary, meta, tuning};
use std::process::ExitCode;
use translator::{EmissionServing, Kept, Placing, Translating};

fn main() -> ExitCode {
    if let Err(unkept) = tuning::Tuning::read() {
        eprintln!("{}: {unkept:?}", tuning::Tuning::file().display());
        return ExitCode::FAILURE;
    }
    let served = [
        NAME.translator_socket()
            .serve_translating::<tuning::Tuning, ordinary::Input, ordinary::Output>(NAME.socket()),
        NAME.meta_translator_socket()
            .serve_translating::<tuning::Tuning, meta::Input, meta::Output>(NAME.meta_socket()),
        NAME.tuning_socket()
            .serve_tuning(|tuning: &tuning::Tuning, input: tuning::Input| {
                tuning::Answerable::answer(&input, tuning)
            }),
        NAME.emission_socket().serve_emitting::<Emission>(),
    ];
    let mut code = ExitCode::SUCCESS;
    for socket in served {
        match socket {
            Ok(serving) => {
                let _ = serving.join();
            }
            Err(error) => {
                eprintln!("{error}");
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}
