//! A Nexus served by `nexus-serving` and a translator served by this crate,
//! paired in one process: the translator carries every meta query to the
//! Nexus whole, a meta Subscribe of the configuration stays open, and a
//! configuration change made through the meta lane reaches it. The
//! configuration is the Nexus's alone; the translator keeps none.

#![cfg(feature = "text")]

#[path = "pair/readiness.rs"]
mod readiness;

use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use futures_channel::mpsc::{UnboundedSender, unbounded};
use nexus::{Acknowledged, Acknowledging, Listening as ListeningInput, ListeningQuery, Unobserved};
use nexus_exchange::lane::{Frame, Kind, Lane, LaneReading, LaneWriting};
use nexus_exchange::{
    Admission, ComponentName, ComponentTitle, FrameDeadline, Named, RetryDelay, UnixAdmission,
};
use nexus_serving::{
    EmissionLane, Emitting, Listeners, Listening, MetaAnswering, MetaConnection, MetaServing,
    Reply, SocketPaths,
};
use shared_translator::Caller;
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use signal::{Contracted, Greeting};
use translator_serving::{
    Budgeting, Connection, ConnectionServing, DepthLimit, EmissionAnswering, Endpoint,
    MetaTranslating, NexusFailure, NodeLimit, PublicTranslating, TextLimits, Translator,
    TranslatorBootstrap, TranslatorServing, ValidTextBudget,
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
    Acknowledged,
    }
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
enum NexusCall {
    Query(MetaQuery),
    Listening(ListeningInput),
}

impl ListeningQuery for NexusCall {
    fn listening(listening: ListeningInput) -> Self {
        Self::Listening(listening)
    }

    fn is_listening(&self) -> bool {
        matches!(self, Self::Listening(_))
    }
}

impl Contracted for NexusCall {
    const CONTRACT_DIGEST: signal::ContractDigest =
        signal::Handshake::of_source("Signal [ :nexus:[ Listening Acknowledged ] ] [ Query.MetaQuery Listening ] [ Answer.MetaAnswer Acknowledged ] []")
            .contract_digest;
}

impl Greeting for NexusCall {
    const GREETING: signal::ContractDigest = <NexusCall as Contracted>::CONTRACT_DIGEST;
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
enum NexusResponse {
    Configured(i64),
    Followed(signal::Frame<Configuration, i64>),
    Acknowledged(Acknowledged),
}

impl Acknowledging for NexusResponse {
    fn acknowledged(acknowledged: Acknowledged) -> Self {
        Self::Acknowledged(acknowledged)
    }

    fn is_acknowledged(&self) -> bool {
        matches!(self, Self::Acknowledged(_))
    }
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
        let NexusCall::Query(query) = call else {
            panic!("the library handles Listening");
        };
        match query {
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

    fn public_call(_caller: Caller, _input: MetaQuery) -> NexusCall {
        NexusCall::Query(MetaQuery::Subscribe)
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

    fn meta_call(_caller: Caller, query: MetaQuery) -> NexusCall {
        NexusCall::Query(query)
    }

    fn meta_answered(response: NexusResponse) -> Result<MetaAnswer, NexusFailure> {
        Ok(match response {
            NexusResponse::Configured(value) => MetaAnswer::Configured(value),
            NexusResponse::Followed(signal::Frame::Opened(configuration)) => {
                MetaAnswer::Opened(configuration)
            }
            NexusResponse::Followed(signal::Frame::Changed(value)) => MetaAnswer::Changed(value),
            NexusResponse::Acknowledged(_) => MetaAnswer::Acknowledged,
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

fn admission() -> UnixAdmission {
    UnixAdmission::new(Duration::from_secs(2), Duration::from_millis(5)).expect("admission")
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
    let listeners =
        Arc::new(Listeners::<Paired>::bind(&place, admission()).expect("the Nexus binds"));
    let nexus = Arc::new(PairedNexus::default());
    let emission_lane = Arc::new(EmissionLane::new(
        SocketPaths::<Paired>::from(&place).translator,
        admission(),
        |_| {},
    ));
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
                    Arc::clone(&emission_lane),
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

const TRANSLATOR_RUNTIME: &str = "TRANSLATOR_PAIR_TEST_RUNTIME";

#[test]
fn translator_process() {
    let Some(directory) = std::env::var_os(TRANSLATOR_RUNTIME) else {
        return;
    };
    let directory = directory.into_string().expect("UTF-8 runtime");
    let bootstrap = TranslatorBootstrap {
        place: Place {
            place_name: PlaceName("paired".into()),
            runtime: Runtime(directory.clone()),
            state: State(directory),
        },
        admission: Admission {
            frame_deadline: FrameDeadline(2000),
            retry_delay: RetryDelay(5),
        },
        text_limits: TextLimits {
            node_limit: NodeLimit(64),
            depth_limit: DepthLimit(8),
        },
    };
    let Err(error) = PairedTranslator::serve(PairedTranslator, bootstrap);
    panic!("translator stopped: {error}");
}

struct TranslatorChild(Child);

impl Drop for TranslatorChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_translator_started_before_its_nexus_observes_the_startup_emission() {
    use std::time::Instant;

    let directory = fixture("readiness");
    let place = Place {
        place_name: PlaceName("paired".into()),
        runtime: Runtime(directory.to_string_lossy().into_owned()),
        state: State(directory.to_string_lossy().into_owned()),
    };
    let paths = SocketPaths::<Paired>::from(&place);
    let mut translator = TranslatorChild(
        Command::new(std::env::current_exe().expect("this binary"))
            .args(["--exact", "translator_process"])
            .env(TRANSLATOR_RUNTIME, &directory)
            .spawn()
            .expect("translator process"),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !paths.meta_translator.exists() {
        assert!(translator.0.try_wait().expect("child status").is_none());
        assert!(Instant::now() < deadline, "translator binds first");
        std::thread::sleep(Duration::from_millis(5));
    }

    let (starting, started) = mpsc::channel();
    let emissions = Arc::new(EmissionLane::new(
        paths.translator,
        admission(),
        move |lane| {
            starting
                .send(lane.emit::<_, Ping>(&Ping::Ping))
                .expect("startup outcome");
        },
    ));
    assert_eq!(
        emissions.emit::<_, Ping>(&Ping::Ping),
        Err(Unobserved::Unsubmitted)
    );
    let listener = std::os::unix::net::UnixListener::bind(&paths.meta).expect("Nexus starts");
    listener.set_nonblocking(true).expect("nonblocking");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let served = {
        let _runtime = runtime.enter();
        let listener = tokio::net::UnixListener::from_std(listener).expect("Tokio listener");
        let lane = Arc::clone(&emissions);
        runtime.spawn(async move {
            let stream = tokio::time::timeout(Duration::from_secs(5), listener.accept())
                .await
                .expect("Listening in time")
                .expect("accept")
                .0
                .into_std()
                .expect("stream");
            MetaConnection::<PairedNexus>::serve(
                stream,
                Arc::new(PairedNexus::default()),
                admission(),
                lane,
            )
            .await;
        })
    };
    // Drive the single-threaded reactor while awaiting the blocking startup emission.
    let outcome = runtime.block_on(async {
        tokio::task::spawn_blocking(move || {
            started
                .recv_timeout(Duration::from_secs(5))
                .expect("startup outcome")
        })
        .await
        .expect("startup")
    });
    assert_eq!(outcome, Ok(Ping::Ping));

    drop(translator);
    runtime.block_on(served).expect("Listening connection ends");
    assert_eq!(
        emissions.emit::<_, Ping>(&Ping::Ping),
        Err(Unobserved::Unsubmitted)
    );
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}
