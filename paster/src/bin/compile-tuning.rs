//! What the translator is first started with: a datom in, its signal file out.

use translator::Compiling;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::io::stdin().compile::<paster::tuning::Tuning>()
}
