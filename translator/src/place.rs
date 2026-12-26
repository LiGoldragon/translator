//! The names in a place: each follows the name of its Nexus.

use crate::Socket;
use std::path::PathBuf;

/// The name of a Nexus.
#[derive(Clone, Copy, Debug)]
pub struct Name(pub &'static str);

/// What stands in a place under a Nexus's name.
pub trait Placing {
    /// The Nexus's socket: signal.
    fn socket(&self) -> Socket;
    /// The Nexus's meta socket: signal.
    fn meta_socket(&self) -> Socket;
    /// The translator's socket: a datom in, a datom out.
    fn translator_socket(&self) -> Socket;
    /// The translator's meta socket: a datom in, a datom out.
    fn meta_translator_socket(&self) -> Socket;
    /// The translator's tuning socket, its own: a datom in, a datom out.
    fn tuning_socket(&self) -> Socket;
    /// The translator's emission socket, which its Nexus dials: signal.
    fn emission_socket(&self) -> Socket;
    /// The Nexus's Matrix file.
    fn matrix(&self) -> PathBuf;
    /// The translator's own Matrix file.
    fn translator_matrix(&self) -> PathBuf;
}

impl Placing for Name {
    fn socket(&self) -> Socket {
        Socket(PathBuf::from(format!("{}.sock", self.0)))
    }
    fn meta_socket(&self) -> Socket {
        Socket(PathBuf::from(format!("{}-meta.sock", self.0)))
    }
    fn translator_socket(&self) -> Socket {
        Socket(PathBuf::from(format!("{}-translator.sock", self.0)))
    }
    fn meta_translator_socket(&self) -> Socket {
        Socket(PathBuf::from(format!("{}-meta-translator.sock", self.0)))
    }
    fn tuning_socket(&self) -> Socket {
        Socket(PathBuf::from(format!("{}-tuning.sock", self.0)))
    }
    fn emission_socket(&self) -> Socket {
        Socket(PathBuf::from(format!("{}-emission.sock", self.0)))
    }
    fn matrix(&self) -> PathBuf {
        PathBuf::from(format!("{}-matrix.signal", self.0))
    }
    fn translator_matrix(&self) -> PathBuf {
        PathBuf::from(format!("{}-translator-matrix.signal", self.0))
    }
}
