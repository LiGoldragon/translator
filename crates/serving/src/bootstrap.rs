//! The frame a translator is started with.

use nexus_serving::{Bootstrapped, TranslatorBootstrapValue};

use crate::error::TranslatorError;
pub use crate::generated::BootstrapReading;
use crate::generated::TranslatorBootstrap;

/// The decoded bootstrap with its obligation to answer the launcher.
pub type TranslatorStartup = Bootstrapped<TranslatorBootstrap>;

impl TranslatorBootstrapValue for TranslatorBootstrap {}

/// The one bootstrap frame the pair launcher writes on standard input is
/// read, then standard input is closed. A local duplicate is kept for the
/// reply after Listening is acknowledged.
impl BootstrapReading for TranslatorBootstrap {
    fn read_standard_input() -> Result<Bootstrapped<Self>, TranslatorError> {
        let bootstrap = Bootstrapped::read(std::io::stdin().lock())?;
        nix::unistd::close(0).map_err(|errno| TranslatorError::Io(errno.into()))?;
        Ok(bootstrap)
    }
}
