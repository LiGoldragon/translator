//! The emission of a paste, as its design has it.

#[path = "../code/emission.rs"]
pub mod emission;
#[cfg(feature = "datom")]
#[path = "../code/translator.rs"]
pub mod translator;

#[cfg(feature = "datom")]
mod emit;
