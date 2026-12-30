//! What maker says, holds and emits, as its design has it.

#[path = "../code/emission.rs"]
pub mod emission;
#[path = "../code/maker.rs"]
pub mod maker;
#[path = "../code/matrix.rs"]
pub mod matrix;
#[path = "../code/meta.rs"]
pub mod meta;
#[cfg(feature = "datom")]
#[path = "../code/translator.rs"]
pub mod translator;

#[cfg(feature = "datom")]
mod emit;
