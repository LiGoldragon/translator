//! What maker says, holds and emits, as its design has it.

#[path = "../code/maker.rs"]
#[rustfmt::skip]
pub mod maker;
#[path = "../code/maker_meta.rs"]
#[rustfmt::skip]
pub mod maker_meta;
#[cfg(feature = "datom")]
#[path = "../code/maker_translator.rs"]
#[rustfmt::skip]
pub mod maker_translator;

/// The modules that maker's import.
pub use translator_contract::{nexus, translator};

#[cfg(feature = "datom")]
mod emit;
