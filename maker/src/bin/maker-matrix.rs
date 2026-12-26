//! Compiles the Nexus's Matrix from one datom, before its first start.
use translator::Compiling;
fn main() -> std::process::ExitCode {
    maker::matrix::Kept::compile()
}
