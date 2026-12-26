//! What every process call shares: its types, and the trait that makes a type
//! a call. Written in `ethos/library.ethos`; nothing here is by hand.

#[rustfmt::skip]
#[path = "generated/library.rs"]
mod generated;

pub use generated::*;
