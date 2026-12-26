//! maker: the Nexus that makes a Nexus, the example of Vision nexus.
//!
//! `design` holds its Ethos, `code` the Rust the generator made of it. What
//! is written by hand is each part's own way: `operation`, what the Nexus
//! does with an input, and `translating`, how the translator makes its one
//! call and names what came back.

#[rustfmt::skip]
#[path = "../code/emission.rs"]
pub mod emission;
#[rustfmt::skip]
#[path = "../code/maker.rs"]
pub mod maker;
#[rustfmt::skip]
#[path = "../code/matrix.rs"]
pub mod matrix;
#[rustfmt::skip]
#[path = "../code/meta.rs"]
pub mod meta;

#[cfg(feature = "datom")]
#[rustfmt::skip]
#[path = "../code/calls.rs"]
pub mod calls;
#[cfg(feature = "datom")]
#[rustfmt::skip]
#[path = "../code/tuning.rs"]
pub mod tuning;

pub mod operation;
#[cfg(feature = "datom")]
pub mod translating;

use translator::{Kept, Name, Placing};

/// The name every socket and file of this Nexus follows.
pub const NAME: Name = Name("maker");

impl Kept for matrix::Kept {
    fn file() -> std::path::PathBuf {
        NAME.matrix()
    }
}
