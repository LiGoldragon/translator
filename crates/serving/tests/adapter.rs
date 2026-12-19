//! A translator names its Nexus, its two Signals and its emission. The
//! adapter emits the effect in the world without a hand-written serving body.

#![cfg(feature = "text")]

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use nexus::Unobserved;
use nexus_exchange::lane::{Frame, Kind, Lane, LaneReading, LaneWriting};
use nexus_exchange::{ComponentName, ComponentTitle, Named, UnixAdmission};
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use signal::{ByteViewable, Contracted, Greeting, Restorable, Signal, Signalizable};
use translator_contract::Emittable;
use translator_serving::{
    Connection, ConnectionServing, Endpoint, Translating, Translator, ValidTextBudget,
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

impl Contracted for Query {
    const CONTRACT_DIGEST: signal::ContractDigest =
        signal::Handshake::of_source("Signal [] [ Count.Integer ] [] []").contract_digest;
}

impl Contracted for Reply {
    const CONTRACT_DIGEST: signal::ContractDigest =
        signal::Handshake::of_source("Signal [] [] [ Counted.Integer ] []").contract_digest;
}

impl Greeting for Query {
    const GREETING: signal::ContractDigest =
        signal::Handshake::composed(Self::CONTRACT_DIGEST, &[Reply::CONTRACT_DIGEST]);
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
    type PublicInput = Query;
    type PublicOutput = Reply;
    type MetaInput = Query;
    type MetaOutput = Reply;
    type Emission = Double;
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
        admission: UnixAdmission::new(Duration::from_secs(1), Duration::from_millis(5))
            .expect("admission"),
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
