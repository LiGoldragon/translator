//! The meta CLI: one datom to the translator's meta socket.
use translator::{Placing, Speaking};
fn main() -> std::process::ExitCode {
    maker::NAME.meta_translator_socket().speak()
}
