//! The bodies a translator writes.

#[cfg(feature = "text")]
use datom_codec::{Composing, Datomizable};
use nexus_exchange::Named;
#[cfg(feature = "text")]
use shared_translator::Caller;
#[cfg(feature = "text")]
use translator_contract::NexusFailure;

#[cfg(feature = "text")]
use crate::calling::NexusCalling;

/// A translator: the process that speaks text for the Nexus `Component`. It
/// keeps nothing: every value a person sets is the Nexus's, kept in its
/// Matrix, and reaches the translator inside the emission that needs it.
pub trait Translator: Send + Sync + 'static {
    /// The Nexus it speaks for, whose name gives the sockets.
    type Component: Named;
}

/// The ordinary text lane: the Nexus's public contract, and the call that
/// carries a query of it to the Nexus with its Caller. Every answer of the
/// call's exchange is written back as it comes, until the Nexus ends it.
#[cfg(feature = "text")]
pub trait PublicTranslating: Translator {
    /// The public contract's query, read from a CLI's text.
    type PublicInput: Composing;
    /// The public contract's answer, written back as text.
    type PublicOutput: Datomizable;
    /// The call the Nexus's public socket answers.
    type PublicCall: NexusCalling<Self::PublicResponse>;
    /// What the Nexus's public socket answers a call with.
    type PublicResponse;

    /// The call carrying the query and the Caller it came from.
    fn public_call(caller: Caller, input: Self::PublicInput) -> Self::PublicCall;

    /// The answer a response carries, or the failure the Nexus answered with.
    fn public_answered(response: Self::PublicResponse) -> Result<Self::PublicOutput, NexusFailure>;
}

/// The meta text lane: the Nexus's meta contract, every query of it carried
/// to the Nexus whole, and every answer of its exchange written back as it
/// comes, until the Nexus ends it.
#[cfg(feature = "text")]
pub trait MetaTranslating: Translator {
    /// The meta contract's query, read from the meta CLI's text.
    type MetaInput: Composing;
    /// The meta contract's answer, written back as text.
    type MetaOutput: Datomizable;
    /// The call the Nexus's meta socket answers.
    type MetaCall: NexusCalling<Self::MetaResponse>;
    /// What the Nexus's meta socket answers a call with.
    type MetaResponse;

    /// The call carrying the query and the Caller it came from.
    fn meta_call(caller: Caller, input: Self::MetaInput) -> Self::MetaCall;

    /// The answer a response carries, or the failure the Nexus answered with.
    fn meta_answered(response: Self::MetaResponse) -> Result<Self::MetaOutput, NexusFailure>;
}
