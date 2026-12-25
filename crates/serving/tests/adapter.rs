//! A translator that names its Nexus, its two calls and its emission, and
//! writes nothing else, is served whole: a query is carried to its Nexus in
//! the call that envelops it with its Caller, the call's answer is read as
//! the contract's output or the Nexus's failure, and an emission is answered
//! with the outcome it emits.

#![cfg(feature = "text")]

use std::io::ErrorKind;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use nexus::Unobserved;
use nexus_exchange::lane::{Frame, Kind, Lane, LaneReading, LaneWriting};
use nexus_exchange::{ComponentName, ComponentTitle, Named, ValidAdmission};
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use shared_translator::{Caller, ProcessId};
use signal::{
    ByteViewable, Conclusion, Delivery, Dispatch, FrameCapacity, FrameError, FrameReading,
    FrameWriting, Greeting, Restorable, Signal, Signalizable,
};
use translator_contract::{Answered, Emittable, Enveloping};
use translator_serving::{
    Connection, ConnectionServing, Endpoint, NexusFailure, Translating, Translator, ValidTextBudget,
};

const LIMIT: usize = 4096;

#[derive(
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
    datom_codec::Datomizable,
    datom_codec::Compositional,
    Clone,
    Debug,
    PartialEq,
)]
enum Query {
    Count(i64),
}

#[derive(
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
    datom_codec::Datomizable,
    datom_codec::Compositional,
    Clone,
    Debug,
    PartialEq,
)]
enum Reply {
    Counted(i64),
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
struct Call {
    caller: Caller,
    query: Query,
}

impl Greeting for Call {
    const GREETING: signal::ContractDigest =
        signal::Handshake::of_source("Signal [] [ Call.{ Caller Query } ] [] []").contract_digest;
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
enum Response {
    Answered(Reply),
    Failed(String),
}

/// The call says how it carries a query.
impl Enveloping for Call {
    type Caller = Caller;
    type Input = Query;
    type Response = Response;

    fn enveloped(caller: Caller, query: Query) -> Self {
        Self { caller, query }
    }
}

/// The answer says how it is read.
impl Answered for Response {
    type Output = Reply;

    fn answered(response: Self) -> Result<Reply, NexusFailure> {
        match response {
            Self::Answered(reply) => Ok(reply),
            Self::Failed(message) => Err(NexusFailure(message)),
        }
    }
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
struct Double(i64);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
struct Doubled(i64);

/// The emission says how it is emitted.
impl Emittable for Double {
    type Outcome = Doubled;

    fn emit(&self) -> Result<Doubled, Unobserved> {
        Ok(Doubled(self.0 * 2))
    }
}

struct Counter;

impl Named for Counter {
    fn name() -> ComponentName {
        ComponentName("counter".into())
    }

    fn title() -> ComponentTitle {
        ComponentTitle("Counter Nexus".into())
    }
}

/// A counter's translator: what it names, and nothing written.
struct CounterTranslator;

impl Translator for CounterTranslator {
    type Component = Counter;
}

impl Translating for CounterTranslator {
    type PublicCall = Call;
    type MetaCall = Call;
    type Emission = Double;
}

fn fixture(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("translator-adapter-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("fixture directory");
    directory
}

/// Serves one request on `lane` to `endpoint` of the translator placed in
/// `runtime` and returns every frame it is answered with.
fn served(runtime: &Path, endpoint: Endpoint, lane: Lane, payload: &[u8]) -> Vec<Frame> {
    let place = Place {
        place_name: PlaceName("counter".into()),
        runtime: Runtime(runtime.to_string_lossy().into_owned()),
        state: State(runtime.to_string_lossy().into_owned()),
    };
    let connection = Connection {
        translator: &CounterTranslator,
        place: &place,
        endpoint,
        admission: ValidAdmission {
            deadline: Duration::from_secs(1),
            frame_capacity: LIMIT,
            retry_delay: Duration::from_millis(5),
        },
        budget: ValidTextBudget {
            nodes: 64,
            depth: 8,
        },
    };
    let (mut client, mut server) = UnixStream::pair().expect("socket pair");
    client
        .write_lane_frame(
            &Frame {
                lane,
                kind: Kind::Request,
                payload: payload.to_vec(),
            },
            LIMIT,
        )
        .expect("request frame");
    std::thread::scope(|scope| {
        // The served end is the thread's own, so it closes once the request
        // is served and the client reads to the end.
        scope.spawn(move || {
            connection.serve(&mut server).expect("request served");
        });
        let mut frames = Vec::new();
        while let Ok(frame) = client.read_lane_frame(LIMIT) {
            frames.push(frame);
        }
        frames
    })
}

/// A Nexus socket `socket` in `runtime` that greets one connection, checks
/// that its one call envelops `expected` with this process as its Caller,
/// answers it `response` and ends the exchange.
fn nexus(
    runtime: &Path,
    socket: &str,
    expected: Query,
    response: Response,
) -> std::thread::JoinHandle<()> {
    let listener = UnixListener::bind(runtime.join(socket)).expect("Nexus socket");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("translator connection");
        let capacity = FrameCapacity::from(LIMIT);
        let read = |stream: &mut UnixStream| {
            Signal::<Dispatch<Call>>::from(Vec::from(stream.read_frame(capacity).expect("frame")))
                .restore()
                .expect("dispatch")
        };
        let deliver = |stream: &mut UnixStream, delivery: Delivery<Response>| {
            stream.write_frame(&delivery.signalize().expect("delivery"), capacity)
        };
        let Dispatch::Greet(greeting) = read(&mut stream) else {
            panic!("the translator greets first");
        };
        deliver(&mut stream, Delivery::Greeted(Call::receipt(&greeting))).expect("greeting frame");
        let Dispatch::Query(call) = read(&mut stream) else {
            panic!("the translator puts its query");
        };
        assert_eq!(call.query, expected);
        assert_eq!(
            call.caller.process_id,
            ProcessId(i64::from(std::process::id()))
        );
        let failed = matches!(&response, Response::Failed(_));
        deliver(&mut stream, Delivery::Answer(response)).expect("answer frame");
        // A typed failure ends the translator’s call before it reads End.
        match deliver(&mut stream, Delivery::End(Conclusion::Completed)) {
            Err(FrameError::Io(error)) if failed && error.kind() == ErrorKind::BrokenPipe => {}
            result => result.expect("end frame"),
        }
    })
}

fn text(frame: &Frame) -> &str {
    std::str::from_utf8(&frame.payload).expect("text")
}

#[test]
fn a_public_query_is_enveloped_with_its_caller_and_its_answer_read_back() {
    let directory = fixture("public");
    let answering = nexus(
        &directory,
        "counter.sock",
        Query::Count(3),
        Response::Answered(Reply::Counted(6)),
    );
    let frames = served(&directory, Endpoint::Public, Lane::PublicText, b"Count.3");
    answering.join().expect("Nexus");
    assert_eq!(frames.len(), 2, "{frames:?}");
    assert_eq!(frames[0].kind, Kind::Answered);
    assert_eq!(text(&frames[0]), "Counted.6");
    assert_eq!(frames[1].kind, Kind::Ended);
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

#[test]
fn a_meta_query_is_enveloped_in_the_meta_call() {
    let directory = fixture("meta");
    let answering = nexus(
        &directory,
        "counter-meta.sock",
        Query::Count(4),
        Response::Answered(Reply::Counted(8)),
    );
    let frames = served(&directory, Endpoint::Meta, Lane::MetaText, b"Count.4");
    answering.join().expect("Nexus");
    assert_eq!(frames.len(), 2, "{frames:?}");
    assert_eq!(text(&frames[0]), "Counted.8");
    assert_eq!(frames[1].kind, Kind::Ended);
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

#[test]
fn a_call_the_nexus_failed_is_answered_with_its_failure() {
    let directory = fixture("failed");
    let answering = nexus(
        &directory,
        "counter.sock",
        Query::Count(3),
        Response::Failed("no such count".into()),
    );
    let frames = served(&directory, Endpoint::Public, Lane::PublicText, b"Count.3");
    answering.join().expect("Nexus");
    assert_eq!(frames.len(), 1, "{frames:?}");
    assert_eq!(frames[0].kind, Kind::Failed);
    assert_eq!(text(&frames[0]), r#"Unserved.«Signal("no such count")»"#);
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

#[test]
fn an_emission_is_answered_with_the_outcome_it_emits() {
    let emission = Double(21).signalize().expect("emission");
    let frames = served(
        Path::new("/nonexistent"),
        Endpoint::Public,
        Lane::EmissionSignal,
        emission.bytes(),
    );
    assert_eq!(frames.len(), 1, "{frames:?}");
    assert_eq!(frames[0].kind, Kind::Answered);
    assert_eq!(
        Signal::<Doubled>::from(frames[0].payload.clone())
            .restore()
            .expect("outcome"),
        Doubled(42)
    );
}
