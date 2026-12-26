//! Before the first start: the Matrix and the programs, from their datoms.

use maker::matrix::Maker;
use maker::translator::Programs;
use std::io;
use translator::Compiling;
use translator_contract::{MATRIX, PROGRAMS};

fn main() -> io::Result<()> {
    MATRIX.compile::<Maker>("matrix.datom")?;
    PROGRAMS.compile::<Programs>("programs.datom")
}
