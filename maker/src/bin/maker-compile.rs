//! Before the first start: the Matrix, from its datom.

use maker::matrix::Maker;
use std::io;
use translator::Compiling;
use translator_contract::MATRIX;

fn main() -> io::Result<()> {
    MATRIX.compile::<Maker>("matrix.datom")
}
