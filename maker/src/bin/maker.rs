//! The CLI: one datom to the translator's socket.
use translator::{Placing, Speaking};
fn main() -> std::process::ExitCode {
    maker::NAME.translator_socket().speak()
}
