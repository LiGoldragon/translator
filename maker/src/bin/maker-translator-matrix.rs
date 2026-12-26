//! Compiles the translator's own Matrix from one datom, before its first start.
use translator::Compiling;
fn main() -> std::process::ExitCode {
    maker::tuning::Tuning::compile()
}
