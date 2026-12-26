//! What a Nexus and its translator share: a question asked on a socket, a
//! socket served, and what is kept in a signal file. All of it is signal.

use std::fmt::Debug;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Mutex;

use signal::{
    Contracted, FrameBody, FrameCapacity, FrameReading, FrameWriting, Restorable, Signal,
    SignalFile, SignalFileRefusal, Signalizable,
};

#[rustfmt::skip]
#[path = "generated/library.rs"]
mod generated;

pub use generated::*;

/// Asked of whoever listens on a socket: one connection, one question, one
/// answer.
pub trait Asking<Answer> {
    fn ask(&self, socket: &Socket) -> Result<Answer, Unobserved>;
}

impl<Question: Signalizable, Answer> Asking<Answer> for Question
where
    Signal<Answer>: Restorable<Answer>,
{
    fn ask(&self, socket: &Socket) -> Result<Answer, Unobserved> {
        let mut connection = UnixStream::connect(&socket.0).map_err(|_| Unobserved::Unsubmitted)?;
        connection.tell(self).map_err(|_| Unobserved::Unsubmitted)?;
        connection
            .read_frame(FrameCapacity::default())
            .map_err(|_| Unobserved::Unanswered(Unanswered::Closed))?
            .restored()
            .map_err(|_| Unobserved::Unanswered(Unanswered::Unreadable))
    }
}

/// A value written on a connection, as one signal.
pub trait Telling {
    fn tell(&mut self, value: &impl Signalizable) -> Result<(), Untold>;
}

/// Why a value was not written.
#[derive(Debug)]
pub enum Untold {
    Unarchivable(rkyv::rancor::Error),
    Unwritten(signal::FrameError),
}

impl<Connection: std::io::Write> Telling for Connection {
    fn tell(&mut self, value: &impl Signalizable) -> Result<(), Untold> {
        let signal = value.signalize().map_err(Untold::Unarchivable)?;
        self.write_frame(&signal, FrameCapacity::default())
            .map_err(Untold::Unwritten)
    }
}

/// One signal read back into its type.
pub trait Restoring {
    fn restored<T>(self) -> Result<T, rkyv::rancor::Error>
    where
        Signal<T>: Restorable<T>;
}

impl Restoring for FrameBody {
    fn restored<T>(self) -> Result<T, rkyv::rancor::Error>
    where
        Signal<T>: Restorable<T>,
    {
        Signal::<T>::from(Vec::from(self)).restore()
    }
}

/// A bound socket, served until the program ends.
pub trait Serving {
    /// Hands over each connection, on a thread of its own. The program ends
    /// where no more can be accepted.
    fn each(&self, connected: impl Fn(UnixStream) + Sync) -> !;

    /// Answers each input with its output.
    fn serve<Input, Output>(&self, answer: impl Fn(&Input) -> Output + Sync) -> !
    where
        Signal<Input>: Restorable<Input>,
        Output: Signalizable,
    {
        self.each(|mut connection| {
            let input = match connection.read_frame(FrameCapacity::default()) {
                Ok(frame) => frame.restored::<Input>(),
                Err(error) => return eprintln!("no input came: {error}"),
            };
            match input {
                Ok(input) => connection.tell(&answer(&input)).said("an output"),
                Err(error) => eprintln!("an input was not read: {error}"),
            }
        })
    }
}

impl Serving for UnixListener {
    fn each(&self, connected: impl Fn(UnixStream) + Sync) -> ! {
        std::thread::scope(|scope| {
            loop {
                match self.accept() {
                    Ok((connection, _)) => {
                        scope.spawn(|| connected(connection));
                    }
                    Err(error) => {
                        eprintln!("no more connections: {error}");
                        std::process::exit(1)
                    }
                }
            }
        })
    }
}

/// A failure nobody is left to be told of, said on the standard error.
pub trait Saying {
    fn said(self, what: &str);
}

impl<Failure: Debug> Saying for Result<(), Failure> {
    fn said(self, what: &str) {
        if let Err(failure) = self {
            eprintln!("{what} was not told: {failure:?}");
        }
    }
}

/// What a program keeps: one signal file, and the same value in memory.
pub struct Kept<Matrix> {
    file: SignalFile,
    matrix: Mutex<Matrix>,
}

pub trait Keeping<Matrix> {
    fn read(&self) -> Matrix;

    /// Changes the value, in the file first. A file that cannot be written
    /// ends the thread, so its caller is given no answer, and nothing changes.
    fn change(&self, change: impl FnOnce(&mut Matrix));
}

impl<Matrix: Contracted> TryFrom<PathBuf> for Kept<Matrix>
where
    Signal<Matrix>: Restorable<Matrix>,
{
    type Error = SignalFileRefusal;

    fn try_from(path: PathBuf) -> Result<Self, SignalFileRefusal> {
        let file = SignalFile::from(path);
        let matrix = Mutex::new(file.read()?);
        Ok(Self { file, matrix })
    }
}

impl<Matrix: Clone + Contracted + Signalizable> Keeping<Matrix> for Kept<Matrix> {
    fn read(&self) -> Matrix {
        self.matrix
            .lock()
            .expect("no thread ends holding it")
            .clone()
    }

    fn change(&self, change: impl FnOnce(&mut Matrix)) {
        let mut held = self.matrix.lock().expect("no thread ends holding it");
        let mut next = held.clone();
        change(&mut next);
        let written = self.file.write(&next);
        if written.is_ok() {
            *held = next;
        }
        drop(held);
        written.expect("the change is kept");
    }
}
