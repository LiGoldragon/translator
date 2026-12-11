//! The frame a translator is started with.

use shared_translator::{FrameCapacity, FrameReading, Restorable, Signal};

use crate::error::TranslatorError;
pub use crate::generated::BootstrapReading;
use crate::generated::TranslatorBootstrap;

/// The one bootstrap frame the pair launcher writes on standard input is
/// read, then standard input is closed.
impl BootstrapReading for TranslatorBootstrap {
    fn read_standard_input() -> Result<Self, TranslatorError> {
        let body = std::io::stdin()
            .read_frame(FrameCapacity::default())
            .map_err(TranslatorError::Frame)?;
        let bootstrap = Signal::<Self>::from(Vec::<u8>::from(body))
            .restore()
            .map_err(TranslatorError::Unarchivable)?;
        nix::unistd::close(0).map_err(|errno| TranslatorError::Io(errno.into()))?;
        Ok(bootstrap)
    }
}
