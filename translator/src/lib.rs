//! The translator library, the same for every Nexus.
//!
//! A Nexus and its translator stand in one place, the directory they are
//! started in. Each socket there carries one kind of thing, and each
//! connection one question and its answer:
//!
//! | socket | who dials | in | out |
//! |---|---|---|---|
//! | `<name>.sock` | the translator, another Nexus | an input, in signal | its output |
//! | `<name>-meta.sock` | the translator, another Nexus | a meta input, in signal | its output |
//! | `<name>-translator.sock` | a CLI | an input, a datom | its output, a datom |
//! | `<name>-meta-translator.sock` | the meta CLI | a meta input, a datom | its output, a datom |
//! | `<name>-tuning.sock` | the tuning CLI | a tuning, a datom | its answer, a datom |
//! | `<name>-emission.sock` | the Nexus | an emission, in signal | its outcome |
//!
//! A text socket takes the datom until its writer closes, and answers one
//! line. A signal socket takes one frame and answers one frame.

#[rustfmt::skip]
#[path = "../code/translator.rs"]
mod code;
mod kept;
mod place;
mod socket;

pub use code::*;
pub use kept::*;
pub use place::*;
pub use socket::*;

#[cfg(feature = "datom")]
mod call;
#[cfg(feature = "datom")]
mod text;

#[cfg(feature = "datom")]
pub use call::*;
#[cfg(feature = "datom")]
pub use text::*;
