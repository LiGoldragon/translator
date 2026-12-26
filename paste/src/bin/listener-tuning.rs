//! The tuning CLI: one datom to the translator's own socket.
use translator::{Placing, Speaking};
fn main() -> std::process::ExitCode {
    listener_paste::NAME.tuning_socket().speak()
}
