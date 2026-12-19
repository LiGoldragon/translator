//! A Nexus served by `nexus-serving` and a translator served by this crate,
//! paired in one process: the translator carries every meta query to the
//! Nexus whole, a meta Subscribe of the configuration stays open, and a
//! configuration change made through the meta lane reaches it. The
//! configuration is the Nexus's alone; the translator keeps none.

#[path = "pair/readiness.rs"]
mod readiness;

use std::io::Read;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use futures_channel::mpsc::{UnboundedSender, unbounded};
use nexus::Unobserved;
use nexus_exchange::lane::{Frame, Kind, Lane, LaneReading, LaneWriting};
use nexus_exchange::{
    Admission, ComponentName, ComponentTitle, FrameDeadline, MatrixKeeper, MatrixPlacing, Named,
    RetryDelay, UnixAdmission,
};
use nexus_serving::{
    Bootstrap, BootstrapMember, BootstrapReplyRestoring, BootstrapSending, Bootstrapped,
    EmissionLane, Emitting, Listening, ListeningNexus, MetaAnswering, MetaConnection, MetaServing,
    Reply, SocketPaths,
};
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use signal::{Contracted, FrameCapacity, FrameReading, Greeting};
use translator_contract::Emittable;
use translator_serving::{
    Budgeting, Connection, ConnectionServing, DepthLimit, Endpoint, NodeLimit, TextLimits,
    Translating, Translator, TranslatorBootstrap, ValidTextBudget,
};

const LIMIT: usize = 4096;

macro_rules! scenarios {
    ($($case:ident),+ $(,)?) => {
        [$(
            libtest_mimic::Trial::test(stringify!($case), || {
                $case();
                Ok(())
            }),
        )+]
    };
}
use scenarios;

fn main() {
    readiness::dispatch();
    let arguments = libtest_mimic::Arguments::from_args();
    let mut scenarios = Vec::from(scenarios![
        a_configuration_change_made_through_the_meta_lane_reaches_an_open_meta_subscription,
        a_translator_started_before_its_nexus_observes_the_startup_emission,
        moving_the_translator_bootstrap_keeps_its_wire_representation,
    ]);
    scenarios.extend(readiness::scenarios());
    libtest_mimic::run(&arguments, scenarios).exit();
}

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

impl Contracted for Configuration {
    const CONTRACT_DIGEST: signal::ContractDigest =
        signal::Handshake::of_source("Library [] [ Configuration.{ Option<Integer> Readiness } ]")
            .contract_digest;
}

impl Contracted for MetaQuery {
    const CONTRACT_DIGEST: signal::ContractDigest =
        signal::Handshake::of_source("Signal [] [ Configure.Integer Subscribe ] [] []")
            .contract_digest;
}

impl Contracted for MetaAnswer {
    const CONTRACT_DIGEST: signal::ContractDigest = signal::Handshake::of_source(
        "Signal [] [] [ Configured.Integer Opened.Configuration Changed.Integer ] []",
    )
    .contract_digest;
}

impl Greeting for MetaQuery {
    const GREETING: signal::ContractDigest =
        signal::Handshake::composed(Self::CONTRACT_DIGEST, &[MetaAnswer::CONTRACT_DIGEST]);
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
struct PairedNexus {
    setting: Mutex<Option<i64>>,
    following: Mutex<Vec<UnboundedSender<signal::Frame<Configuration, i64>>>>,
}

impl From<Configuration> for PairedNexus {
    fn from(matrix: Configuration) -> Self {
        Self {
            setting: Mutex::new(matrix.setting),
            following: Mutex::new(Vec::new()),
        }
    }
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
    type Query = MetaQuery;
    type Response = MetaAnswer;
    type State = Configuration;
    type Change = i64;

    fn answer(&self, query: MetaQuery) -> Reply<MetaAnswer, Configuration, i64> {
        let mut setting = self.setting.lock().expect("setting");
        let mut following = self.following.lock().expect("following");
        match query {
            MetaQuery::Configure(value) => {
                *setting = Some(value);
                following
                    .retain(|sender| sender.unbounded_send(signal::Frame::Changed(value)).is_ok());
                Reply::Once(MetaAnswer::Configured(value))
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

    fn subscribed(frame: signal::Frame<Configuration, i64>) -> MetaAnswer {
        match frame {
            signal::Frame::Opened(configuration) => MetaAnswer::Opened(configuration),
            signal::Frame::Changed(value) => MetaAnswer::Changed(value),
        }
    }
}

/// The translator: it keeps nothing.
struct PairedTranslator;

impl Translator for PairedTranslator {
    type Component = Paired;
}

impl Translating for PairedTranslator {
    type PublicInput = MetaQuery;
    type PublicOutput = MetaAnswer;
    type MetaInput = MetaQuery;
    type MetaOutput = MetaAnswer;
    type Emission = Ping;
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq)]
enum Ping {
    Ping,
}

impl Emittable for Ping {
    type Outcome = Ping;

    fn emit(&self) -> Result<Ping, Unobserved> {
        Ok(self.clone())
    }
}

fn admission() -> UnixAdmission {
    UnixAdmission::try_from(&bootstrap_admission()).expect("admission")
}

fn bootstrap_admission() -> Admission {
    Admission {
        frame_deadline: FrameDeadline(2000),
        retry_delay: RetryDelay(5),
    }
}

fn compile_matrix(place: &Place) {
    std::fs::create_dir_all(&place.state.0).unwrap();
    MatrixKeeper::from(place.matrix_path(Paired::name()))
        .write(&PairedNexus::configuration(None))
        .unwrap();
}

fn start_nexus(place: &Place) -> (ListeningNexus<Paired, Configuration>, UnixStream) {
    compile_matrix(place);
    let (mut launcher, input) = UnixStream::pair().unwrap();
    launcher
        .send_bootstrap(&Bootstrap {
            place: place.clone(),
            admission: bootstrap_admission(),
        })
        .unwrap();
    let listening = Bootstrapped::<Bootstrap>::read(input)
        .unwrap()
        .read_matrix::<Paired, Configuration>()
        .unwrap()
        .bind_listeners()
        .unwrap();
    (listening, launcher)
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
    let (bound, _) = start_nexus(&place);
    let listeners = Arc::new(bound.listeners);
    let nexus = Arc::new(PairedNexus::from(bound.matrix));
    let emission_lane = Arc::new(EmissionLane::new(
        SocketPaths::<Paired>::from(&place).translator,
        admission(),
        |_| {},
    ));
    let accepting = {
        let listeners = Arc::clone(&listeners);
        let nexus = Arc::clone(&nexus);
        let runtime = runtime.handle().clone();
        std::thread::spawn(move || {
            for _ in 0..3 {
                let stream = listeners.accept_meta().unwrap();
                runtime.spawn(MetaConnection::<PairedNexus>::serve(
                    stream,
                    Arc::clone(&nexus),
                    admission(),
                    Arc::clone(&emission_lane),
                ));
            }
        })
    };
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
    accepting.join().unwrap();
    drop(listeners);
    std::fs::remove_dir_all(directory).unwrap();
}

struct TranslatorChild(Child);

impl Drop for TranslatorChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn a_translator_started_before_its_nexus_observes_the_startup_emission() {
    let directory = fixture("readiness");
    let place = Place {
        place_name: PlaceName("paired".into()),
        runtime: Runtime(directory.to_string_lossy().into_owned()),
        state: State(directory.to_string_lossy().into_owned()),
    };
    let paths = SocketPaths::<Paired>::from(&place);
    let watch = readiness::watch_runtime(paths.meta_translator.parent().unwrap());
    let (mut launcher, input) = UnixStream::pair().unwrap();
    let translator = TranslatorChild(
        readiness::translator_command(&directory)
            .stdin(Stdio::from(OwnedFd::from(input)))
            .spawn()
            .expect("translator process"),
    );
    launcher
        .send_bootstrap(&TranslatorBootstrap {
            place: place.clone(),
            admission: bootstrap_admission(),
            text_limits: TextLimits {
                node_limit: NodeLimit(64),
                depth_limit: DepthLimit(8),
            },
        })
        .unwrap();
    readiness::await_socket(&watch, &paths.meta_translator);
    assert!(!paths.meta.exists(), "translator binds first");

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
    let (bound, _) = start_nexus(&place);
    let (accepting, accepted) = mpsc::channel();
    let listeners = std::thread::spawn(move || {
        accepting.send(bound.listeners.accept_meta()).unwrap();
        bound.listeners
    });
    let accepted = accepted
        .recv_timeout(Duration::from_secs(5))
        .expect("Listening in time")
        .expect("meta connection");
    let listeners = listeners.join().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let served = runtime.spawn(MetaConnection::<PairedNexus>::serve(
        accepted,
        Arc::new(PairedNexus::from(bound.matrix)),
        admission(),
        Arc::clone(&emissions),
    ));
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
    launcher
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let reply = launcher
        .read_frame(FrameCapacity::default())
        .unwrap()
        .restore_bootstrap_reply()
        .unwrap();
    assert_eq!(reply, BootstrapMember::Translator);
    assert_eq!(launcher.read(&mut [0]).unwrap(), 0, "exactly one reply");

    drop(translator);
    runtime.block_on(served).expect("Listening connection ends");
    assert_eq!(
        emissions.emit::<_, Ping>(&Ping::Ping),
        Err(Unobserved::Unsubmitted)
    );
    drop(listeners);
    std::fs::remove_dir_all(directory).expect("fixture cleanup");
}

fn moving_the_translator_bootstrap_keeps_its_wire_representation() {
    use signal::{ByteViewable, Signalizable};

    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    struct PreviousBootstrap {
        place: Place,
        admission: Admission,
        text_limits: PreviousTextLimits,
    }

    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    struct PreviousTextLimits {
        node_limit: i64,
        depth_limit: i64,
    }

    let shared = TranslatorBootstrap {
        place: Place {
            place_name: PlaceName("paired".into()),
            runtime: Runtime("/runtime".into()),
            state: State("/state".into()),
        },
        admission: bootstrap_admission(),
        text_limits: TextLimits {
            node_limit: NodeLimit(64),
            depth_limit: DepthLimit(8),
        },
    };
    let previous = PreviousBootstrap {
        place: shared.place.clone(),
        admission: shared.admission.clone(),
        text_limits: PreviousTextLimits {
            node_limit: shared.text_limits.node_limit.0,
            depth_limit: shared.text_limits.depth_limit.0,
        },
    };
    assert_eq!(
        shared.signalize().unwrap().bytes(),
        previous.signalize().unwrap().bytes()
    );
}
