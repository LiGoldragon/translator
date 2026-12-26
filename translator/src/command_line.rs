//! The programs a person runs.

use std::error::Error;
use std::io::{Read, Stdin, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;

use datom_codec::Composing;
use signal::{Contracted, SignalFileWriting, Signalizable};

use crate::Reading;

/// The environment variable that holds the path of a CLI's socket.
pub struct SocketVariable(pub &'static str);

pub trait Dialing {
    /// Writes the one datom it was given on the socket, and prints what came
    /// back.
    fn dial(&self) -> Result<(), Box<dyn Error>>;
}

impl Dialing for SocketVariable {
    fn dial(&self) -> Result<(), Box<dyn Error>> {
        let socket = std::env::var(self.0).map_err(|error| format!("{}: {error}", self.0))?;
        let datom = std::env::args().nth(1).ok_or("give one datom")?;
        let mut connection =
            UnixStream::connect(&socket).map_err(|error| format!("{socket}: {error}"))?;
        connection.write_all(datom.as_bytes())?;
        connection.shutdown(Shutdown::Write)?;
        let mut answer = String::new();
        connection.read_to_string(&mut answer)?;
        if answer.is_empty() {
            return Err("no answer came".into());
        }
        print!("{answer}");
        Ok(())
    }
}

pub trait Compiling {
    /// Reads one datom, and writes its signal file on the standard output.
    fn compile<T: Composing + Contracted + Signalizable>(self) -> Result<(), Box<dyn Error>>;
}

impl Compiling for Stdin {
    fn compile<T: Composing + Contracted + Signalizable>(mut self) -> Result<(), Box<dyn Error>> {
        let mut text = String::new();
        self.read_to_string(&mut text)?;
        let value = text.typed::<T>().map_err(|error| format!("{error:?}"))?;
        std::io::stdout().write_signal_file(&value)?;
        Ok(())
    }
}
