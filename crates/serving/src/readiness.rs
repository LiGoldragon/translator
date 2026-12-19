//! Readiness belongs to the pair launcher. The child's bootstrap socket
//! carries its binary reply; the service manager's address stays here.

use std::ffi::OsStr;
use std::io;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram, UnixStream};
use std::path::Path;

use nexus_serving::BootstrapReply;
use tokio::net::UnixStream as AsyncUnixStream;

/// The service manager's environment key.
pub const NOTIFY_SOCKET: &str = "NOTIFY_SOCKET";
/// The launcher is already the unit's main PID; the datagram is its readiness.
pub const READY_DATAGRAM: &[u8] = b"READY=1";

/// One notification to the service manager.
#[derive(Debug)]
pub(crate) struct ManagerNotification(SocketAddr);

pub(crate) trait ManagerNotifying: Sized {
    fn from_address(address: Option<&OsStr>) -> io::Result<Option<Self>>;
    fn ready(self) -> io::Result<()>;
}

impl ManagerNotifying for ManagerNotification {
    fn from_address(address: Option<&OsStr>) -> io::Result<Option<Self>> {
        let Some(address) = address.filter(|address| !address.is_empty()) else {
            return Ok(None);
        };
        let socket = match address.as_encoded_bytes() {
            [b'/', ..] => SocketAddr::from_pathname(Path::new(address)),
            [b'@', name @ ..] if !name.is_empty() => SocketAddr::from_abstract_name(name),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected an absolute Unix socket path or an @abstract socket name",
            )),
        }?;
        Ok(Some(Self(socket)))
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

pub(crate) trait PairReadiness {
    async fn notify_when_ready(self, notification: Option<ManagerNotification>);
}

impl PairReadiness for PairReplies {
    async fn notify_when_ready(self, notification: Option<ManagerNotification>) {
        let (nexus, translator) = tokio::join!(self.nexus.listening(), self.translator.listening());
        if let Some(notification) = notification {
            match (nexus, translator) {
                (Ok(()), Ok(())) => {
                    if let Err(error) = notification.ready() {
                        eprintln!("Pair readiness notification failed: {error}");
                    }
                }
                (Err(error), _) => eprintln!("Nexus readiness was not reported: {error}"),
                (_, Err(error)) => eprintln!("Translator readiness was not reported: {error}"),
            }
        }
    }
}

trait MemberListening {
    async fn listening(self) -> io::Result<()>;
}

impl MemberListening for UnixStream {
    async fn listening(self) -> io::Result<()> {
        self.set_nonblocking(true)?;
        let stream = AsyncUnixStream::from_std(self)?;
        let mut reply = [0];
        loop {
            stream.readable().await?;
            match stream.try_read(&mut reply) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(_) => break,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) => return Err(error),
            }
        }
        let BootstrapReply::Listening = BootstrapReply::try_from(reply[0])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{ManagerNotification, ManagerNotifying};
    use std::ffi::OsStr;
    use std::io::ErrorKind;

    #[test]
    fn unset_or_empty_means_no_notification() {
        assert!(ManagerNotification::from_address(None).unwrap().is_none());
        assert!(
            ManagerNotification::from_address(Some(OsStr::new("")))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn relative_and_nameless_destinations_are_invalid() {
        for target in ["relative.sock", "@"] {
            let error = ManagerNotification::from_address(Some(OsStr::new(target))).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput);
        }
    }
}
