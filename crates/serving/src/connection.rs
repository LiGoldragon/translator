//! One connection to a translator socket: one request, and its answers.

use std::os::unix::net::UnixStream;
use std::path::Path;

use datom_codec::{Composing, Datomizable};
use nexus::{MetaQuery, MetaResponse, Unobserved};
use nexus_exchange::lane::{Frame, Kind, Lane, LaneReading, LaneWriting, Textual, TransportError};
use nexus_exchange::{AdmissionAccess, DeadlineStream, UnixAdmission};
use nexus_querying::Patience;
use nexus_serving::{Rejection, SocketPaths};
use shared_translator::placement::Place;
use signal::{ByteViewable, FrameCapacity, Signalizable};

use crate::Translating;
use crate::budget::ValidTextBudget;
use crate::calling::{EmissionRestoring, NexusCalling};
use crate::error::TranslatorError;
use crate::generated::{Budgeting, EmissionAnswering, Endpoint};
use crate::translating::Translator;

/// One connection to one of a translator's sockets, and what it is served
/// under.
pub struct Connection<'a, T> {
    pub translator: &'a T,
    pub place: &'a Place,
    /// The socket the connection came in on.
    pub endpoint: Endpoint,
    pub admission: UnixAdmission,
    /// The budget all text is read within: the bootstrap's.
    pub budget: ValidTextBudget,
}

pub trait ConnectionServing {
    /// Serves one connection: its one request frame, read within the
    /// admission deadline, then its answers. A text request is answered with
    /// each answer of its exchange and then `Ended`, or with `Failed`
    /// carrying the refusal or failure that ended it; an emission with its
    /// one outcome, or `Failed`.
    fn serve(&self, stream: &mut UnixStream) -> Result<(), TranslatorError>;
}

impl<T> ConnectionServing for Connection<'_, T>
where
    T: Translating + EmissionAnswering,
    T::PublicInput: Composing + NexusCalling<T::PublicOutput>,
    T::PublicOutput: Datomizable,
    T::MetaInput: Composing,
    T::MetaOutput: Datomizable,
    MetaQuery<T::MetaInput, T::MetaOutput>: NexusCalling<MetaResponse<T::MetaOutput>>,
{
    fn serve(&self, stream: &mut UnixStream) -> Result<(), TranslatorError> {
        let mut io = self.deadline(stream)?;
        let request = io
            .read_lane_frame(signal::MAXIMUM_SIGNAL_BYTES)
            .map_err(TranslatorError::Transport)?;
        if request.kind != Kind::Request {
            return Err(TranslatorError::Transport(TransportError::InvalidLength));
        }
        if !self.carries(&request.lane) {
            return match request.lane {
                Lane::EmissionSignal => self.reject(stream, Rejection::Unadmitted),
                lane => self.end(stream, lane, Err(TranslatorError::LaneUnavailable)),
            };
        }
        drop(io);
        let paths = SocketPaths::<T::Component>::from(self.place);
        let answered = match request.lane {
            Lane::EmissionSignal => return self.emission(stream, request.payload),
            Lane::PublicText => self.carried(
                stream,
                &request,
                &paths.public,
                |query: T::PublicInput| query,
                |output: T::PublicOutput| Ok(output),
            ),
            Lane::MetaText => self.carried(
                stream,
                &request,
                &paths.meta,
                |query: T::MetaInput| MetaQuery::<_, T::MetaOutput>::Input(query),
                |response| match response {
                    MetaResponse::Output(output) => Ok(output),
                    MetaResponse::Acknowledged(_) => {
                        Err(TranslatorError::UnexpectedAcknowledgement)
                    }
                },
            ),
        };
        self.end(stream, request.lane, answered)
    }
}

impl<T: Translator> Connection<'_, T> {
    /// Whether the socket carries `lane`; a request on a lane it does not
    /// carry is refused before it is read. The translator keeps nobody out;
    /// who may reach its sockets is the host's.
    fn carries(&self, lane: &Lane) -> bool {
        match self.endpoint {
            Endpoint::Public => matches!(lane, Lane::PublicText | Lane::EmissionSignal),
            Endpoint::Meta => *lane == Lane::MetaText,
        }
    }

    /// Reads a text request within the bootstrap's budget into the query
    /// `Input`, carries it whole to the Nexus `socket` as the call `call`
    /// makes of it, and writes back every answer of its exchange as text on
    /// the request's lane, as it comes, until the Nexus ends it.
    fn carried<Input, Call, Response, Output>(
        &self,
        stream: &UnixStream,
        request: &Frame,
        socket: &Path,
        call: impl FnOnce(Input) -> Call,
        answered: impl Fn(Response) -> Result<Output, TranslatorError>,
    ) -> Result<(), TranslatorError>
    where
        Input: Composing,
        Output: Datomizable,
        Call: NexusCalling<Response>,
    {
        let mut budget = self.budget.budget();
        let text = request.text().map_err(TranslatorError::Transport)?;
        let query = shared_translator::decode::<Input>(&text, &mut budget)
            .map_err(TranslatorError::Unreadable)?;
        call(query).call(
            socket,
            Patience::Progress(self.admission.deadline()),
            FrameCapacity::from(signal::MAXIMUM_SIGNAL_BYTES),
            |response| {
                let output = answered(response)?;
                self.write(stream, &Self::text(request.lane.clone(), &output))
            },
        )
    }

    /// Restores the Nexus's emission and answers it with the outcome the
    /// translator observed doing it. An emission that does not restore is
    /// refused before the call, answered `Failed` with the Signal of
    /// [`Rejection::Undecodable`]; an emission the translator rejected before
    /// its call is answered `Failed` with its rejection. An emission that went
    /// unanswered, or whose outcome does not archive, is not answered: the
    /// call may have been made, and the Nexus reads it unanswered.
    fn emission(&self, stream: &UnixStream, payload: Vec<u8>) -> Result<(), TranslatorError>
    where
        T: EmissionAnswering,
    {
        let Ok(emission) = T::Emission::restored(payload) else {
            return self.reject(stream, Rejection::Undecodable);
        };
        let outcome = match self.translator.emitted(emission) {
            Ok(outcome) => outcome,
            Err(Unobserved::Rejected(rejection)) => return self.reject(stream, rejection),
            Err(Unobserved::Unanswered | Unobserved::Unsubmitted) => return Ok(()),
        };
        let outcome = outcome.signalize().map_err(TranslatorError::Unarchivable)?;
        self.write(
            stream,
            &Frame {
                lane: Lane::EmissionSignal,
                kind: Kind::Answered,
                payload: outcome.bytes().to_vec(),
            },
        )
    }

    /// Answers an emission refused before the call with the Signal of its
    /// rejection.
    fn reject(&self, stream: &UnixStream, rejection: Rejection) -> Result<(), TranslatorError> {
        let rejection = rejection
            .signalize()
            .map_err(TranslatorError::Unarchivable)?;
        self.write(
            stream,
            &Frame {
                lane: Lane::EmissionSignal,
                kind: Kind::Failed,
                payload: rejection.bytes().to_vec(),
            },
        )
    }

    /// Ends a text answer: `Ended` after its last answer, or `Failed`
    /// carrying what ended it.
    fn end(
        &self,
        stream: &UnixStream,
        lane: Lane,
        answered: Result<(), TranslatorError>,
    ) -> Result<(), TranslatorError> {
        let ending = match answered {
            Ok(()) => Frame {
                lane,
                kind: Kind::Ended,
                payload: Vec::new(),
            },
            Err(error) => Frame {
                lane,
                kind: Kind::Failed,
                payload: error.to_string().into_bytes(),
            },
        };
        self.write(stream, &ending)
    }

    /// An answer on a text lane: the value as its canonical text.
    fn text(lane: Lane, value: &impl Datomizable) -> Frame {
        Frame {
            lane,
            kind: Kind::Answered,
            payload: shared_translator::encode(value).into_bytes(),
        }
    }

    /// The connection again, its every read and write within the admission
    /// deadline from now.
    fn deadline(&self, stream: &UnixStream) -> Result<DeadlineStream, TranslatorError> {
        DeadlineStream::new(
            stream.try_clone().map_err(TranslatorError::Io)?,
            self.admission.deadline(),
        )
        .map_err(TranslatorError::Io)
    }

    /// Writes one frame back within the admission deadline.
    fn write(&self, stream: &UnixStream, frame: &Frame) -> Result<(), TranslatorError> {
        let mut output = self.deadline(stream)?;
        output
            .write_lane_frame(frame, signal::MAXIMUM_SIGNAL_BYTES)
            .map_err(TranslatorError::Transport)
    }
}
