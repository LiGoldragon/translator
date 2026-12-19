//! The Nexus a translator speaks for.

use nexus_exchange::Named;

/// A translator speaks text for a Nexus; its name gives the sockets.
/// The translator keeps no configuration of its own.
pub trait Translator: Send + Sync + 'static {
    type Component: Named;
}
