//! The translator, as every Nexus has it: a datom from a CLI becomes an input
//! of the Nexus, and its output a datom; an emission from the Nexus becomes a
//! call, and what came back its outcome.
//!
//! What one translator writes by hand: `emit` for each of its emissions, its
//! calls, and which program each call runs.

mod command_line;
mod datom;
mod process;
mod serving;

#[rustfmt::skip]
#[path = "generated/library.rs"]
mod generated;

pub use command_line::{Compiling, Dialing, SocketVariable};
pub use datom::{Reading, Writing};
pub use generated::*;
pub use process::{Returned, Runnable, Tuned};
pub use serving::Translating;
