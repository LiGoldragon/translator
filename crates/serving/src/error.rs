//! What goes wrong for a translator, and the text a client is answered with.

use nexus_exchange::ExchangeError;
use nexus_exchange::lane::TransportError;
use shared_translator::FrameError;
use translator_contract::NexusFailure;

use crate::generated::LaunchFailure;

/// What goes wrong serving one connection.
#[derive(Debug)]
pub enum TranslatorError {
    Io(std::io::Error),
    Frame(FrameError),
    Transport(TransportError),
    /// The request's text did not decode: the codec's own error, kept whole.
    #[cfg(feature = "datom")]
    Unreadable(datom_codec::Error),
    /// A Signal value did not archive or restore: the archive's own error,
    /// kept whole.
    Unarchivable(rkyv::rancor::Error),
    /// The exchange with the Nexus failed: its own error, kept whole.
    Exchange(ExchangeError),
    Signal(String),
    /// The request came on a socket that does not carry its lane, and was
    /// refused before it was read.
    LaneUnavailable,
}

impl std::fmt::Display for TranslatorError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for TranslatorError {}

/// An error as a client is answered with it, as a datom.
#[cfg(feature = "datom")]
#[derive(Clone, Debug, PartialEq, Eq, datom_codec::Datomizable)]
pub enum Failure {
    /// The request's text did not decode: the codec's own error, whole.
    Unreadable(datom_codec::Error),
    /// Any other, in its words.
    Unserved(String),
}

#[cfg(feature = "datom")]
impl From<TranslatorError> for Failure {
    fn from(error: TranslatorError) -> Self {
        match error {
            TranslatorError::Unreadable(error) => Self::Unreadable(error),
            error => Self::Unserved(error.to_string()),
        }
    }
}

impl From<ExchangeError> for TranslatorError {
    fn from(error: ExchangeError) -> Self {
        match error {
            ExchangeError::Frame(FrameError::Io(error)) => Self::Io(error),
            ExchangeError::Frame(error) => Self::Frame(error),
            other => Self::Exchange(other),
        }
    }
}

impl From<NexusFailure> for TranslatorError {
    fn from(failure: NexusFailure) -> Self {
        Self::Signal(failure.0)
    }
}

/// A pair launch's failure is its cause in words: the cause's own error is
/// not kept, so it cannot be downcast, and `source` is `None`.
impl From<Box<dyn std::error::Error>> for LaunchFailure {
    fn from(failure: Box<dyn std::error::Error>) -> Self {
        Self(failure.to_string())
    }
}

impl std::fmt::Display for LaunchFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for LaunchFailure {}
