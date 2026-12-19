//! The frame a translator is started with.

#[cfg(feature = "text")]
use nexus_serving::BootstrapReturn;
use nexus_serving::Bootstrapped;

use crate::error::TranslatorError;
pub use crate::generated::BootstrapReading;
use crate::generated::TranslatorBootstrap;

/// Either a bootstrap read from the startup channel or a standalone value
/// supplied by an embedding caller.
pub enum TranslatorStartup {
    Input(Bootstrapped<TranslatorBootstrap>),
    Standalone(TranslatorBootstrap),
}

impl From<Bootstrapped<TranslatorBootstrap>> for TranslatorStartup {
    fn from(input: Bootstrapped<TranslatorBootstrap>) -> Self {
        Self::Input(input)
    }
}

impl From<TranslatorBootstrap> for TranslatorStartup {
    fn from(bootstrap: TranslatorBootstrap) -> Self {
        Self::Standalone(bootstrap)
    }
}

impl From<&TranslatorBootstrap> for TranslatorStartup {
    fn from(bootstrap: &TranslatorBootstrap) -> Self {
        Self::from(bootstrap.clone())
    }
}

#[cfg(feature = "text")]
impl TranslatorStartup {
    pub(crate) fn into_parts(self) -> (TranslatorBootstrap, Option<BootstrapReturn>) {
        match self {
            Self::Input(input) => input.into_parts(),
            Self::Standalone(bootstrap) => (bootstrap, None),
        }
    }
}

/// The one bootstrap frame the pair launcher writes on standard input is
/// read, then standard input is closed.
impl BootstrapReading for TranslatorBootstrap {
    fn read_standard_input() -> Result<Bootstrapped<Self>, TranslatorError> {
        let bootstrap = Bootstrapped::read(std::io::stdin().lock())?;
        nix::unistd::close(0).map_err(|errno| TranslatorError::Io(errno.into()))?;
        Ok(bootstrap)
    }
}
