//! A Nexus served by `nexus-serving` and a translator served by this crate,
//! paired in one process: the translator carries every meta query to the
//! Nexus whole, a meta Subscribe of the configuration stays open, and a
//! configuration change made through the meta lane reaches it. The
//! configuration is the Nexus's alone; the translator keeps none.

#![cfg(feature = "text")]

use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_channel::mpsc::{UnboundedSender, unbounded};
use nexus::Unobserved;
use nexus_exchange::lane::{Frame, Kind, Lane, LaneReading, LaneWriting};
use nexus_exchange::{ComponentName, ComponentTitle, Named, ValidAdmission};
use nexus_serving::{Listeners, Listening, MetaAnswering, MetaConnection, MetaServing, Reply};
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use shared_translator::{Caller, PeerIdentity, ProcessId, UserId};
use signal::{Contracted, Greeting};
use translator_serving::{
    Budgeting, Connection, ConnectionServing, EmissionAnswering, Endpoint, MetaTranslating,
    NexusFailure, PublicTranslating, Translator, ValidTextBudget,
};

const LIMIT: usize = 4096;

/// Derives every text and wire value of the pair's meta contract bears.
macro_rules! text_value {
    ($item:item) => {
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
        $item
    };
}

text_value! {
    enum Readiness {
        Ready,
        Awaiting,
    }
}

text_value! {
    /// The Nexus's configuration: its one setting, and whether it is ready.
    struct Configuration {
        setting: Option<i64>,
        readiness: Readiness,
    }
}

text_value! {
    /// The meta query, read from the meta CLI's text and carried to the
    /// Nexus whole.
    enum MetaQuery {
        Configure(i64),
        Subscribe,
    }
}

text_value! {
    /// The meta CLI's answer: the setting configured, or a frame of the
    /// configuration stream.
    enum MetaAnswer {
        Configured(i64),
        Opened(Configuration),
        Changed(i64),
    }
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
struct NexusCall {
    caller: Caller,
    query: MetaQuery,
}

impl Contracted for NexusCall {
    const CONTRACT_DIGEST: signal::ContractDigest =
        signal::Handshake::of_source("Signal [] [ Call.{ Caller MetaQuery } ] [] []")
            .contract_digest;
}

impl Greeting for NexusCall {
    const GREETING: signal::ContractDigest = <NexusCall as Contracted>::CONTRACT_DIGEST;
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
enum NexusResponse {
    Configured(i64),
    Followed(signal::Frame<Configuration, i64>),
}

struct Paired;

impl Named for Paired {
    fn name() -> ComponentName {
        ComponentName("paired".into())
    }

    fn title() -> ComponentTitle {
        ComponentTitle("Paired Nexus".into())
    }
}

type Frames = Pin<Box<dyn futures_util::Stream<Item = signal::Frame<Configuration, i64>> + Send>>;

/// The Nexus's meta side: its setting, and every subscription following it.
#[derive(Default)]
struct PairedNexus {
    setting: Mutex<Option<i64>>,
    following: Mutex<Vec<UnboundedSender<signal::Frame<Configuration, i64>>>>,
}

impl PairedNexus {
    fn configuration(setting: Option<i64>) -> Configuration {
        Configuration {
            setting,
            readiness: match setting {
                Some(_) => Readiness::Ready,
                None => Readiness::Awaiting,
            },
        }
    }

    /// Ends every subscription: each stream finishes, and its exchange ends.
    fn finish(&self) {
        self.following.lock().expect("following").clear();
    }
}

impl MetaAnswering for PairedNexus {
    type Component = Paired;
    type Query = NexusCall;
    type Response = NexusResponse;
    type State = Configuration;
    type Change = i64;

    fn answer(&self, call: NexusCall) -> Reply<NexusResponse, Configuration, i64> {
        let mut setting = self.setting.lock().expect("setting");
        let mut following = self.following.lock().expect("following");
        match call.query {
            MetaQuery::Configure(value) => {
                *setting = Some(value);
                following
                    .retain(|sender| sender.unbounded_send(signal::Frame::Changed(value)).is_ok());
                Reply::Once(NexusResponse::Configured(value))
            }
            MetaQuery::Subscribe => {
                let (sender, frames) = unbounded();
                sender
                    .unbounded_send(signal::Frame::Opened(Self::configuration(*setting)))
                    .expect("opened");
                following.push(sender);
                Reply::Subscribed(signal::Stream::from(Box::pin(frames) as Frames))
            }
        }
    }

    fn subscribed(frame: signal::Frame<Configuration, i64>) -> NexusResponse {
        NexusResponse::Followed(frame)
    }
}

/// The translator: it keeps nothing.
struct PairedTranslator;

impl Translator for PairedTranslator {
    type Component = Paired;
}

impl PublicTranslating for PairedTranslator {
    type PublicInput = MetaQuery;
    type PublicOutput = MetaAnswer;
    type PublicCall = NexusCall;
    type PublicResponse = NexusResponse;

    fn public_call(caller: Caller, _input: MetaQuery) -> NexusCall {
        NexusCall {
            caller,
            query: MetaQuery::Subscribe,
        }
    }

    fn public_answered(_response: NexusResponse) -> Result<MetaAnswer, NexusFailure> {
        Err(NexusFailure("the pair has no public contract".into()))
    }
}

impl MetaTranslating for PairedTranslator {
    type MetaInput = MetaQuery;
    type MetaOutput = MetaAnswer;
    type MetaCall = NexusCall;
    type MetaResponse = NexusResponse;

    fn meta_call(caller: Caller, query: MetaQuery) -> NexusCall {
        NexusCall { caller, query }
    }

    fn meta_answered(response: NexusResponse) -> Result<MetaAnswer, NexusFailure> {
        Ok(match response {
            NexusResponse::Configured(value) => MetaAnswer::Configured(value),
            NexusResponse::Followed(signal::Frame::Opened(configuration))
            | NexusResponse::Followed(signal::Frame::Lagged(configuration)) => {
                MetaAnswer::Opened(configuration)
            }
            NexusResponse::Followed(signal::Frame::Changed(value)) => MetaAnswer::Changed(value),
        })
    }
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
enum Ping {
    Ping,
}

impl EmissionAnswering for PairedTranslator {
    type Emission = Ping;
    type Outcome = Ping;

    fn emitted(&self, emission: Ping) -> Result<Ping, Unobserved> {
        Ok(emission)
    }
}

fn admission() -> ValidAdmission {
    ValidAdmission {
        deadline: Duration::from_secs(2),
        frame_capacity: LIMIT,
        retry_delay: Duration::from_millis(5),
    }
}

fn fixture(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("translator-pair-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("fixture directory");
    directory
}

/// The translator's side of the pair: what each of its connections is served
/// under.
struct TranslatorSide {
    translator: PairedTranslator,
    place: Place,
}

impl TranslatorSide {
    /// Serves one meta request carrying `query` on a thread of the `scope`,
    /// and returns the meta CLI's end of it.
    fn requested<'scope>(
        &'scope self,
        scope: &'scope std::thread::Scope<'scope, '_>,
        query: &MetaQuery,
    ) -> UnixStream {
        let (mut client, mut server) = UnixStream::pair().expect("socket pair");
        client
            .write_lane_frame(
                &Frame {
                    lane: Lane::MetaText,
                    kind: Kind::Request,
                    payload: shared_translator::encode(query).into_bytes(),
                },
                LIMIT,
            )
            .expect("request frame");
        scope.spawn(move || {
            Connection {
                translator: &self.translator,
                place: &self.place,
                endpoint: Endpoint::Meta,
                admission: admission(),
                budget: budget(),
            }
            .serve(&mut server)
            .expect("request served");
        });
        client
    }
}

fn budget() -> ValidTextBudget {
    ValidTextBudget {
        nodes: 64,
        depth: 8,
    }
}

/// The next frame the meta CLI reads: one answer, as text.
fn answer(client: &mut UnixStream) -> MetaAnswer {
    let frame = client.read_lane_frame(LIMIT).expect("an answer");
    assert_eq!(frame.kind, Kind::Answered, "{frame:?}");
    let text = std::str::from_utf8(&frame.payload).expect("answer text");
    shared_translator::decode::<MetaAnswer>(text, &mut budget().budget()).expect("a meta answer")
}

fn ended(client: &mut UnixStream) {
    let frame = client.read_lane_frame(LIMIT).expect("the end");
    assert_eq!(frame.kind, Kind::Ended, "{frame:?}");
}

#[test]
fn a_configuration_change_made_through_the_meta_lane_reaches_an_open_meta_subscription() {
    let directory = fixture("subscription");
    let place = Place {
        place_name: PlaceName("paired".into()),
        runtime: Runtime(directory.to_string_lossy().into_owned()),
        state: State(directory.to_string_lossy().into_owned()),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let this_process = PeerIdentity {
        user_id: UserId(i64::from(nix::unistd::getuid().as_raw())),
        process_id: ProcessId(i64::from(std::process::id())),
    };
    let listeners = Arc::new(
        Listeners::<Paired>::bind(&place, admission(), this_process).expect("the Nexus binds"),
    );
    let nexus = Arc::new(PairedNexus::default());
    {
        let listeners = Arc::clone(&listeners);
        let nexus = Arc::clone(&nexus);
        let runtime = runtime.handle().clone();
        std::thread::spawn(move || {
            while let Ok(stream) = listeners.accept_meta() {
                runtime.spawn(MetaConnection::<PairedNexus>::serve(
                    stream,
                    Arc::clone(&nexus),
                    admission(),
                ));
            }
        });
    }
    let side = TranslatorSide {
        translator: PairedTranslator,
        place,
    };
    std::thread::scope(|scope| {
        let mut subscriber = side.requested(scope, &MetaQuery::Subscribe);
        assert_eq!(
            answer(&mut subscriber),
            MetaAnswer::Opened(Configuration {
                setting: None,
                readiness: Readiness::Awaiting,
            }),
            "the readout is the Nexus's, carried whole"
        );

        let mut setter = side.requested(scope, &MetaQuery::Configure(7));
        assert_eq!(answer(&mut setter), MetaAnswer::Configured(7));
        ended(&mut setter);
        assert_eq!(
            answer(&mut subscriber),
            MetaAnswer::Changed(7),
            "the change reaches the open subscription"
        );

        let mut reader = side.requested(scope, &MetaQuery::Subscribe);
        assert_eq!(
            answer(&mut reader),
            MetaAnswer::Opened(Configuration {
                setting: Some(7),
                readiness: Readiness::Ready,
            }),
            "the Nexus is ready once its setting is set"
        );

        nexus.finish();
        ended(&mut subscriber);
        ended(&mut reader);
    });
    let _ = std::fs::remove_dir_all(directory);
}
