//! The translator's part of the Listener that the paste needs: its own
//! tuning socket, and the emission socket the Listener's Nexus dials. It
//! reads its own Matrix, a signal file compiled before the start.

use listener_paste::{NAME, emission::Emission, tuning};
use std::process::ExitCode;
use translator::{EmissionServing, Kept, Placing, Translating};

fn main() -> ExitCode {
    if let Err(unkept) = tuning::Tuning::read() {
        eprintln!("{}: {unkept:?}", tuning::Tuning::file().display());
        return ExitCode::FAILURE;
    }
    let served = [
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
