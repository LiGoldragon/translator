//! The paste of the Listener.
//!
//! `design` holds its Ethos, `code` the Rust the generator made of it:
//! `emission`, what the Listener's Nexus asks and is told; `calls`, the call
//! to the paste program as a type of its own; `tuning`, the translator's own
//! socket. `translating` is the part written by hand: how the call is made,
//! and what each of its ends is named.

#[rustfmt::skip]
#[path = "../code/emission.rs"]
pub mod emission;

#[cfg(feature = "datom")]
#[rustfmt::skip]
#[path = "../code/calls.rs"]
pub mod calls;
#[cfg(feature = "datom")]
#[rustfmt::skip]
#[path = "../code/tuning.rs"]
pub mod tuning;

#[cfg(feature = "datom")]
pub mod translating;

use translator::Name;

/// The name every socket and file here follows: the Listener's.
pub const NAME: Name = Name("listener");
