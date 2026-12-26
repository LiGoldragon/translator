//! The Nexus. Its one argument is the signal file of its Matrix.

use std::os::unix::net::UnixListener;

use nexus::{Asking, Keeping, Kept, Serving, Unobserved};
use paster::emission::{Emission, Outcome, Paste};
use paster::matrix::Matrix;
use paster::meta::{self, Answerable as _, Setting};
use paster::paste::{PasteCallEnd, Text};
use paster::signal::{self, Answerable as _, Output};

struct Paster {
    matrix: Kept<Matrix>,
}

impl signal::Answering for Paster {
    fn paste(&self, text: &Text) -> Result<PasteCallEnd, Output> {
        let matrix = self.matrix.read();
        let outcome: Result<Outcome, Unobserved> = Emission::Paste(Paste {
            text: text.clone(),
            timeout: matrix.timeout,
        })
        .ask(&matrix.translator_socket.0)
        .flatten();
        let Outcome::Pasting(end) = outcome.map_err(Output::Unobserved)?;
        Ok(end)
    }
}

impl meta::Answering for Paster {
    fn configure(&self, setting: &Setting) -> Result<Setting, meta::Output> {
        self.matrix.change(|matrix| match setting.clone() {
            Setting::Timeout(timeout) => matrix.timeout = timeout,
            Setting::TranslatorSocket(socket) => matrix.translator_socket = socket,
        });
        Ok(setting.clone())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("give the signal file")?;
    let paster = Paster {
        matrix: Kept::try_from(std::path::PathBuf::from(path))?,
    };
    let sockets = paster.matrix.read().nexus_sockets;
    let socket = UnixListener::bind(&sockets.socket.0)?;
    let meta_socket = UnixListener::bind(&sockets.meta_socket.0.0)?;
    std::thread::scope(|scope| {
        scope.spawn(|| meta_socket.serve(|input: &meta::Input| input.answer(&paster)));
        socket.serve(|input: &signal::Input| input.answer(&paster))
    })
}
