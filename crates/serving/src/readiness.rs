//! Readiness belongs to the pair launcher. The child's bootstrap socket
//! carries its binary reply; the service manager's address stays here.

use std::ffi::OsStr;
use std::io;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram, UnixStream};
use std::path::Path;
use std::time::Duration;

use nexus_exchange::{ExchangeError, ValueRestoring};
use nexus_serving::{AsyncFrameReading, BootstrapReply};
use signal::FrameCapacity;
use tokio::net::UnixStream as AsyncUnixStream;

/// The service manager's environment key.
pub const NOTIFY_SOCKET: &str = "NOTIFY_SOCKET";
/// The launcher is already the unit's main PID; the datagram is its readiness.
pub const READY_DATAGRAM: &[u8] = b"READY=1";

#[derive(Debug)]
enum ReadinessDiagnostic {
    ManagerAddressUnusable,
    ManagerNotificationFailed,
    MemberReplyRejected,
}

/// One notification to the service manager.
#[derive(Debug)]
pub(crate) struct ManagerNotification(SocketAddr);

impl ManagerNotification {
    pub(crate) fn configured(address: Option<&OsStr>) -> Option<Self> {
        match Self::from_address(address) {
            Ok(notification) => Some(notification),
            Err(error) => {
                eprintln!(
                    "{:?}",
                    (
                        ReadinessDiagnostic::ManagerAddressUnusable,
                        NOTIFY_SOCKET,
                        address,
                        error
                    )
                );
                None
            }
        }
    }

    fn from_address(address: Option<&OsStr>) -> io::Result<Self> {
        let address = address
            .filter(|address| !address.is_empty())
            .ok_or(io::ErrorKind::NotFound)?;
        let socket = match address.as_encoded_bytes() {
            [b'/', ..] => SocketAddr::from_pathname(Path::new(address)),
            [b'@', name @ ..] if !name.is_empty() => SocketAddr::from_abstract_name(name),
            _ => Err(io::ErrorKind::InvalidInput.into()),
        }?;
        Ok(Self(socket))
    }

    fn ready(self) -> io::Result<()> {
        UnixDatagram::unbound()?.send_to_addr(READY_DATAGRAM, &self.0)?;
        Ok(())
    }
}

/// The replies from the Nexus and translator, on distinct bootstrap channels.
pub(crate) struct PairReplies {
    pub nexus: UnixStream,
    pub translator: UnixStream,
}

impl PairReplies {
    pub(crate) async fn notify_when_ready(
        self,
        notification: Option<ManagerNotification>,
        progress: Duration,
    ) {
        let (nexus, translator) = tokio::join!(
            reported(self.nexus, BootstrapReply::NexusListening, progress),
            reported(
                self.translator,
                BootstrapReply::TranslatorAcknowledged,
                progress
            ),
        );
        if nexus
            && translator
            && let Some(notification) = notification
            && let Err(error) = notification.ready()
        {
            eprintln!(
                "{:?}",
                (ReadinessDiagnostic::ManagerNotificationFailed, error)
            );
        }
    }
}

async fn reported(channel: UnixStream, expected: BootstrapReply, progress: Duration) -> bool {
    let reply = read_reply(channel, progress).await;
    if matches!(&reply, Ok(Some(observed)) if *observed == expected) {
        true
    } else {
        eprintln!(
            "{:?}",
            (ReadinessDiagnostic::MemberReplyRejected, expected, reply)
        );
        false
    }
}

async fn read_reply(
    channel: UnixStream,
    progress: Duration,
) -> Result<Option<BootstrapReply>, ExchangeError> {
    channel.set_nonblocking(true)?;
    AsyncUnixStream::from_std(channel)?
        .read_frame_after_idle_async(progress, FrameCapacity::default())
        .await?
        .map(ValueRestoring::restored)
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::ManagerNotification;
    use std::ffi::OsStr;
    use std::io::ErrorKind;

    #[test]
    fn unset_and_empty_destinations_are_missing() {
        for address in [None, Some(OsStr::new(""))] {
            let error = ManagerNotification::from_address(address).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::NotFound);
        }
    }

    #[test]
    fn relative_and_nameless_destinations_are_invalid() {
        for target in ["relative.sock", "@"] {
            let error = ManagerNotification::from_address(Some(OsStr::new(target))).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput);
        }
    }
}
