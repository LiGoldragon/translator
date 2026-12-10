//! What goes wrong for a translator, and the text a client is answered with.

use nexus_exchange::ExchangeError;
use nexus_exchange::lane::TransportError;
use shared_translator::FrameError;

use crate::generated::{NexusFailure, Refusal};

/// What goes wrong serving one connection. A failure answered to a client is
/// this error's text.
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
    /// Refused before the request was carried: its text is the refusal's.
    Refused(Refusal),
}

impl std::fmt::Display for TranslatorError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(refusal) => write!(formatter, "{refusal}"),
            other => write!(formatter, "{other:?}"),
        }
    }
}

impl std::error::Error for TranslatorError {}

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

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::LaneUnavailable => "lane is unavailable on this endpoint",
            Self::ForeignLogin => "caller is outside the bound login",
            Self::UnpairedEmitter => "caller is not the paired Nexus",
            Self::AwaitingSettings => "translator is awaiting settings",
        })
    }
}
