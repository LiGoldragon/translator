//! A translator's two sockets, each accepted on a thread of its own and each
//! connection served on a thread of its own.

use std::borrow::Borrow;
use std::convert::Infallible;
use std::io::ErrorKind;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Arc;

use nexus::{Acknowledging, Listening as ListeningInput, ListeningQuery};
use nexus_exchange::{AdmissionAccess, Named, RetryingAccept, UnixAdmission};
use nexus_querying::{Patience, Querying};
use nexus_serving::{
    BootstrapReply, BootstrapReturn, BootstrapReturning, OwnedListener, SocketBinding, SocketPaths,
};
use shared_translator::placement::Place;
use signal::{Delivery, FrameCapacity};

use crate::budget::ValidTextBudget;
use crate::calling::NexusCalling;
use crate::connection::{Connection, ConnectionServing};
use crate::error::TranslatorError;
use crate::generated::EmissionAnswering;
pub use crate::generated::TranslatorServing;
use crate::generated::{Endpoint, TranslatorBootstrap};
use crate::translating::{MetaTranslating, PublicTranslating, Translator};

/// Both translator sockets of the place the bootstrap names are bound, the
/// meta socket served on a thread of its own and the ordinary socket on this
/// one. It returns only when the ordinary listener fails; the meta listener
/// failing ends the process.
impl<T> TranslatorServing for T
where
    T: PublicTranslating + MetaTranslating + EmissionAnswering,
    T::MetaCall: ListeningQuery,
    T::MetaResponse: Acknowledging,
{
    fn serve<Bootstrap: Borrow<TranslatorBootstrap>>(
        translator: Self,
        bootstrap: Bootstrap,
    ) -> Result<Infallible, TranslatorError> {
        translator.serve_pair(bootstrap.borrow(), None)
    }
}

pub(crate) trait PairServing {
    fn serve_pair(
        self,
        bootstrap: &TranslatorBootstrap,
        launcher: Option<BootstrapReturn>,
    ) -> Result<Infallible, TranslatorError>;
}

impl<T> PairServing for T
where
    T: PublicTranslating + MetaTranslating + EmissionAnswering,
    T::MetaCall: ListeningQuery,
    T::MetaResponse: Acknowledging,
{
    fn serve_pair(
        self,
        bootstrap: &TranslatorBootstrap,
        launcher: Option<BootstrapReturn>,
    ) -> Result<Infallible, TranslatorError> {
        let admission = UnixAdmission::try_from(&bootstrap.admission)
            .map_err(|message| TranslatorError::Signal(message.into()))?;
        let budget = ValidTextBudget::try_from(&bootstrap.text_limits)
            .map_err(|_| TranslatorError::Signal("invalid bootstrap text budget".into()))?;
        let paths = SocketPaths::<T::Component>::from(&bootstrap.place);
        let public = OwnedListener::bind(paths.translator).map_err(TranslatorError::Io)?;
        let meta = OwnedListener::bind(paths.meta_translator).map_err(TranslatorError::Io)?;
        let listening = Listening {
            translator: Arc::new(self),
            place: Arc::new(bootstrap.place.clone()),
            admission,
            budget,
        };
        let meta_listening = listening.clone();
        std::thread::spawn(move || {
            let Err(error) = meta_listening.accept(&meta, Endpoint::Meta);
            let title = T::Component::title().0;
            eprintln!("{title} translator meta listener failed permanently: {error}");
            std::process::exit(1);
        });
        std::thread::spawn(move || {
            let Err(error) =
                announce::<T::MetaCall, T::MetaResponse>(&paths.meta, admission, launcher);
            let title = T::Component::title().0;
            eprintln!("{title} translator readiness exchange failed: {error}");
            std::process::exit(1);
        });
        listening.accept(&public, Endpoint::Public)
    }
}

/// Keep the readiness exchange open while the Nexus serves it. The
/// translator can bind first; a pathname not yet listening is retried with
/// the bootstrap retry delay. EOF makes the next connection a new Listening.
fn announce<Query, Response>(
    socket: &Path,
    admission: UnixAdmission,
    mut launcher: Option<BootstrapReturn>,
) -> Result<Infallible, TranslatorError>
where
    Query: ListeningQuery + NexusCalling<Response>,
    Response: Acknowledging,
{
    loop {
        let stream = match UnixStream::connect(socket) {
            Ok(stream) => stream,
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) =>
            {
                std::thread::sleep(admission.retry_delay());
                continue;
            }
            Err(error) => return Err(TranslatorError::Io(error)),
        };
        let mut exchange = Query::listening(ListeningInput {}).opened(
            stream,
            Patience::Progress(admission.deadline()),
            FrameCapacity::default(),
        )?;
        if !matches!(
            exchange.delivery()?,
            Some(Delivery::Answer(answer)) if answer.is_acknowledged()
        ) {
            return Err(TranslatorError::Signal(
                "Listening was not acknowledged".into(),
            ));
        }
        if let Some(reply) = launcher.take()
            && let Err(error) = reply.report(BootstrapReply::Listening)
        {
            eprintln!("Translator could not report readiness to the pair launcher: {error}");
        }
        if exchange.delivery()?.is_some() {
            return Err(TranslatorError::Signal(
                "a frame followed Acknowledged".into(),
            ));
        }
    }
}

/// What every connection of a translator is served under.
struct Listening<T> {
    translator: Arc<T>,
    place: Arc<Place>,
    admission: UnixAdmission,
    budget: ValidTextBudget,
}

impl<T> Clone for Listening<T> {
    fn clone(&self) -> Self {
        Self {
            translator: Arc::clone(&self.translator),
            place: Arc::clone(&self.place),
            admission: self.admission,
            budget: self.budget,
        }
    }
}

impl<T> Listening<T>
where
    T: PublicTranslating + MetaTranslating + EmissionAnswering,
{
    /// Accepts every connection to `listener`, each served on a thread of its
    /// own, until accepting fails for good.
    fn accept(
        &self,
        listener: &OwnedListener,
        endpoint: Endpoint,
    ) -> Result<Infallible, TranslatorError> {
        loop {
            let (mut stream, _) = listener
                .listener()
                .accept_with_retry(self.admission.retry_delay())
                .map_err(TranslatorError::Io)?;
            let listening = self.clone();
            let endpoint = endpoint.clone();
            std::thread::spawn(move || {
                let connection = Connection {
                    translator: listening.translator.as_ref(),
                    place: listening.place.as_ref(),
                    endpoint,
                    admission: listening.admission,
                    budget: listening.budget,
                };
                if let Err(error) = connection.serve(&mut stream) {
                    let title = <T as Translator>::Component::title().0;
                    eprintln!("{title} translator request failed: {error}");
                }
            });
        }
    }
}
