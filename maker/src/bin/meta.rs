//! Configures the Nexus: one datom, given to its translator's meta socket.

use translator::{Dialing, SocketVariable};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    SocketVariable("MAKER_META_SOCKET").dial()
}
