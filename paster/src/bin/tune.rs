//! Tunes the translator: one datom, given to its tuning socket.

use translator::{Dialing, SocketVariable};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    SocketVariable("PASTER_TUNING_SOCKET").dial()
}
