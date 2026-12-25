//! The serving every translator shares.
//!
//! A translator is the process in front of a Nexus that speaks text for it.
//! It serves two sockets in its place's runtime directory, named after the
//! Nexus: on the ordinary one a CLI's text and the Nexus's emissions, on the
//! meta one the meta CLI's text. Each connection's caller is the kernel's
//! account of its peer; the translator keeps nobody out, and who may reach
//! its sockets is the host's. The translator keeps nothing either: every
//! value a person sets is the Nexus's, kept in its Matrix, and reaches the
//! translator inside the emission that needs it.
//!
//! Text, ordinary and meta alike, is read within the bootstrap's text budget
//! into the Nexus's query, carried whole to the Nexus's socket with its
//! Caller, and every answer of its exchange written back as text, until the
//! Nexus ends the exchange; the translator then writes `Ended`, or `Failed`
//! with what ended it. Every exchange ends, a one-answer exchange after its
//! answer as a subscription after its last frame, so the translator needs no
//! knowledge of which answer is a frame. An emission is answered by the
//! translator in the world, or, refused before the call, with the Signal of
//! its `Rejection`. The pair launcher prepares the place, starts the Nexus
//! and its translator and hands each a bootstrap frame: the Nexus its
//! [`NexusBootstrap`], naming the translator, with a fresh [`InstanceId`],
//! and the translator its [`TranslatorBootstrap`], with the text limits its
//! budget is, which the launcher takes from its configuration. It then waits
//! on events, tokio's signal streams for SIGTERM and SIGINT and a pidfd for
//! each child, and ends both children when it is told to end or when either
//! ends. Told to end, it stops cleanly, and its binary exits 0; a child that
//! ends first is a failure.
//!
//! The lanes, the traits and the pair launcher read and write text, so they
//! are compiled in only under the `text` feature, which a translator turns on.
//! What a translator writes is told under that feature alone, where what it
//! names exists.
#![cfg_attr(
    feature = "text",
    doc = "
What a translator writes is its own bodies: [`Translator`] names its
Nexus, [`PublicTranslating`] and [`MetaTranslating`] its two contracts and
the calls carrying them, and [`EmissionAnswering`] what it does for an
emission. A translator whose Nexus's contracts bear the traits of
`translator-contract` writes the first alone: it names its Nexus, then its
two calls and its emission ([`Translating`]), the serving implements the
other three for it, and its `main` is one call ([`TranslatorRunning`])."
)]
//!
//! The kinds and the traits declared in `ethos/serving.ethos` are generated
//! into `src/generated/serving.rs` by ethos-zero; the flake's check refuses a
//! committed generation that differs from what the source generates.

#![forbid(unsafe_code)]

#[cfg(feature = "text")]
mod adapter;
mod bootstrap;
mod budget;
mod calling;
#[cfg(feature = "text")]
mod connection;
mod error;
#[rustfmt::skip]
#[path = "generated/serving.rs"]
mod generated;
mod instance;
#[cfg(feature = "text")]
mod pair;
#[cfg(feature = "text")]
mod server;
mod translating;

#[cfg(feature = "text")]
pub use adapter::{Translating, TranslatorRunning};
pub use bootstrap::BootstrapReading;
pub use budget::ValidTextBudget;
pub use calling::{EmissionRestoring, NexusCalling};
#[cfg(feature = "text")]
pub use connection::{Connection, ConnectionServing};
#[cfg(feature = "datom")]
pub use error::Failure;
pub use error::TranslatorError;
pub use generated::{
    Budgeting, DIGEST, DepthLimit, EmissionAnswering, Endpoint, LaunchFailure, NexusExecutable,
    NodeLimit, PairStopped, Pairing, TextLimits, TranslatorBootstrap, TranslatorExecutable,
};
pub use instance::FreshInstance;
pub use nexus_serving::{InstanceId, NexusBootstrap, Rejection};
#[cfg(feature = "text")]
pub use pair::{PairReading, PairRunning};
#[cfg(feature = "text")]
pub use server::TranslatorServing;
pub use translating::Translator;
#[cfg(feature = "text")]
pub use translating::{MetaTranslating, PublicTranslating};
pub use translator_contract::NexusFailure;
