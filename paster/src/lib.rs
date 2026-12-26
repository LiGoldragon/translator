//! The paste of the Listener, as a Nexus of its own: its contract with a CLI,
//! with its translator, and what each of the two keeps.

#[rustfmt::skip]
#[path = "generated"]
mod generated {
    pub mod emission;
    pub mod matrix;
    pub mod meta;
    pub mod paste;
    pub mod signal;
    #[cfg(feature = "datom")]
    pub mod call;
    #[cfg(feature = "datom")]
    pub mod tuning;
}

pub use generated::*;

#[cfg(feature = "datom")]
pub mod translating;
