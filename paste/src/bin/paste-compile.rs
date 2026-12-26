//! Before the first start: the programs, from their datom.

use paste::translator::Programs;
use translator::Compiling;
use translator_contract::PROGRAMS;

fn main() -> std::io::Result<()> {
    PROGRAMS.compile::<Programs>("programs.datom")
}
