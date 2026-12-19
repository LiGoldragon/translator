//! The translator's calls to its Nexus, on the exchange layer.

use std::os::unix::net::UnixStream;
use std::path::Path;

use nexus_querying::{ExchangeFollowing, Patience, Querying, QueryingConnection};
use signal::{Delivery, Dispatch, FrameCapacity, Greeting, Restorable, Signal, Signalizable};

use crate::error::TranslatorError;

/// A call a Nexus socket answers with `Response`: one query of its call
/// contract, carried on a connection of its own, the one exchange on it.
pub trait NexusCalling<Response>: Greeting + Sized {
    /// Connects to the socket, greets it, opens the connection's one exchange
    /// with the call and hands each answer to `answered`, until the Nexus
    /// ends the exchange, waiting as `patience` allows. Every exchange ends,
    /// a one-answer exchange after its answer as a subscription after its
    /// last frame, so the call needs no knowledge of which it is: an end
    /// Completed is `Ok`, and a fault or a connection closed before the end
    /// is the error.
    fn call(
        self,
        socket: &Path,
        patience: Patience,
        capacity: FrameCapacity,
        answered: impl FnMut(Response) -> Result<(), TranslatorError>,
    ) -> Result<(), TranslatorError> {
        let stream = UnixStream::connect(socket).map_err(TranslatorError::Io)?;
        self.opened(stream, patience, capacity)?.follow(answered)
    }

    /// Open the typed exchange on a connected stream, for a caller that
    /// reads a readiness answer and keeps the connection alive.
    fn opened(
        self,
        stream: UnixStream,
        patience: Patience,
        capacity: FrameCapacity,
    ) -> Result<impl Querying<Query = Self, Response = Response>, TranslatorError>;
}

impl<Query, Response> NexusCalling<Response> for Query
where
    Query: Greeting,
    Dispatch<Query>: Signalizable,
    Response: rkyv::Archive,
    Signal<Delivery<Response>>: Restorable<Delivery<Response>>,
{
    fn opened(
        self,
        stream: UnixStream,
        patience: Patience,
        capacity: FrameCapacity,
    ) -> Result<impl Querying<Query = Self, Response = Response>, TranslatorError> {
        let mut connection =
            QueryingConnection::<Query, Response>::greeted(stream, patience, capacity)?;
        connection.open(self)?;
        Ok(connection)
    }
}

/// An emission restored from the Signal value the Nexus sends.
pub trait EmissionRestoring: Sized {
    fn restored(payload: Vec<u8>) -> Result<Self, TranslatorError>;
}

impl<Emission> EmissionRestoring for Emission
where
    Emission: rkyv::Archive,
    Signal<Emission>: Restorable<Emission>,
{
    fn restored(payload: Vec<u8>) -> Result<Self, TranslatorError> {
        Signal::<Emission>::from(payload)
            .restore()
            .map_err(TranslatorError::Unarchivable)
    }
}
