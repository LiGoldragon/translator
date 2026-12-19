//! What a Nexus's own contracts bear for its translator.
//!
//! A Nexus declares its contracts, and the serving every translator shares
//! carries them. What that takes of a contract is here, as traits its own
//! types bear, so a translator writes each emission's own way of being
//! emitted and nothing else.
//!
//! An emission bears [`Emittable`]: it says how it is emitted, and the
//! outcome of what was observed doing it, or the [`nexus::Unobserved`] of
//! how it went unobserved: a program that could not be run is
//! `Rejected.Unadmitted`, nothing having been done, and a return that could
//! not be read is `Unanswered`, the call having perhaps been made. It takes
//! no translator: every
//! value its call is made with, the Nexus keeps and sends inside it.
//!
//! The call a Nexus socket answers bears [`Enveloping`], one input of a
//! contract with the Caller it came from, and what the socket answers it
//! with bears [`Answered`], the contract's output or the [`NexusFailure`].
//! The call names its Caller's type itself, so this crate takes nothing from
//! the translator crate that declares it.
//!
//! [`ProcessCall`] is the one call every translator can make: a [`Program`]
//! with its [`Arguments`] and its [`StandardInput`], nothing or one text,
//! within its [`Timeout`]. What it returns is kept to signal's own maximum,
//! `MAXIMUM_SIGNAL_BYTES`, and a return that outgrows it is unanswered. A
//! Nexus puts the program and the timeout in its own emission; the
//! translator makes the call of them and emits it. Emitting it
//! is compiled in only under the `process` feature, which a translator turns
//! on and a Nexus leaves off.
//!
//! The kinds and the traits declared in `ethos/contract.ethos` are generated
//! into `src/generated/contract.rs` by ethos-zero; the flake's check refuses
//! a committed generation that differs from what the source generates.

#![forbid(unsafe_code)]

#[rustfmt::skip]
#[path = "generated/contract.rs"]
mod generated;
#[cfg(feature = "process")]
mod process;

pub use generated::{
    Answered, Argument, Arguments, DIGEST, Emittable, Enveloping, NexusFailure, ProcessCall,
    Program, StandardInput, Timeout,
};
#[cfg(feature = "process")]
pub use process::{ProcessOutcome, Returned, Unfinished, Unstarted};
