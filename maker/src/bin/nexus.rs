//! The Nexus. Its one argument is the signal file of its Matrix.

use std::os::unix::net::UnixListener;

use maker::emission::{Emission, Generate, Generation_Data, Outcome};
use maker::matrix::{Making, Matrix};
use maker::meta::{self, Answerable as _, Setting};
use maker::signal::{self, Answerable as _, CodeDirectory, Make_Data, Output};
use nexus::{Asking, Keeping, Kept, Serving, Unobserved};

struct Maker {
    matrix: Kept<Matrix>,
}

impl signal::Answering for Maker {
    fn make(&self, make: &Make_Data) -> Result<CodeDirectory, Output> {
        let outcome: Result<Outcome, Unobserved> =
            Emission::Generate(Generate(make.design_directory.clone()))
                .ask(&self.matrix.read().translator_socket.0)
                .flatten();
        let Outcome::Generation(generation) = outcome.map_err(Output::Unobserved)?;
        match generation {
            Generation_Data::CodeDirectory(code_directory) => {
                self.matrix.change(|matrix| {
                    matrix.makings.0.push(Making {
                        nexus_name: make.nexus_name.clone(),
                        design_directory: make.design_directory.clone(),
                        code_directory: code_directory.clone(),
                    });
                    matrix.forget();
                });
                Ok(code_directory)
            }
            Generation_Data::Unmade(unmade) => Err(Output::Unmade(unmade)),
        }
    }
}

impl meta::Answering for Maker {
    fn configure(&self, setting: &Setting) -> Result<Setting, meta::Output> {
        self.matrix.change(|matrix| {
            match setting.clone() {
                Setting::MakingsKept(kept) => matrix.makings_kept = kept,
                Setting::TranslatorSocket(socket) => matrix.translator_socket = socket,
            }
            matrix.forget();
        });
        Ok(setting.clone())
    }
}

trait Forgetting {
    /// Lets go of the oldest makings, past the number kept.
    fn forget(&mut self);
}

impl Forgetting for Matrix {
    fn forget(&mut self) {
        let kept = usize::try_from(self.makings_kept.0).unwrap_or(0);
        let past = self.makings.0.len().saturating_sub(kept);
        self.makings.0.drain(..past);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("give the signal file")?;
    let maker = Maker {
        matrix: Kept::try_from(std::path::PathBuf::from(path))?,
    };
    let sockets = maker.matrix.read().nexus_sockets;
    let socket = UnixListener::bind(&sockets.socket.0)?;
    let meta_socket = UnixListener::bind(&sockets.meta_socket.0.0)?;
    std::thread::scope(|scope| {
        scope.spawn(|| meta_socket.serve(|input: &meta::Input| input.answer(&maker)));
        socket.serve(|input: &signal::Input| input.answer(&maker))
    })
}
