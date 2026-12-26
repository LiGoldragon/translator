//! Asks the Nexus: one datom, given to its translator's socket.

use translator::{Dialing, SocketVariable};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    SocketVariable("PASTER_SOCKET").dial()
}
