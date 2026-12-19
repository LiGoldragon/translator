//! Private multi-process readiness fixture, using the real pair launcher,
//! translator, and Nexus meta serving.

use super::{
    Configuration, LIMIT, MetaAnswer, MetaQuery, Paired, PairedNexus, PairedTranslator,
    TranslatorChild, admission, answer, bootstrap_admission, compile_matrix, ended, fixture,
    start_nexus,
};
use nexus_exchange::lane::{Frame, Kind, Lane, LaneWriting};
use nexus_exchange::{ExchangeError, ValueRestoring};
use nexus_serving::{
    Bootstrap, BootstrapMember, BootstrapReplyRestoring, BootstrapSending, Bootstrapped,
    EmissionLane, Listening, MetaConnection, MetaServing, SocketPaths,
};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use nix::sys::signal::{Signal as ProcessSignal, kill};
use nix::unistd::Pid;
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use signal::{Framable, FrameCapacity, FrameReading, Signalizable};
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek, Write};
use std::net::Shutdown;
use std::os::fd::{AsFd, OwnedFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use translator_serving::{
    DepthLimit, NOTIFY_SOCKET, NodeLimit, PairReading, PairRunning, Pairing, READY_DATAGRAM,
    TextLimits, TranslatorBootstrap, TranslatorRunning,
};

const PAIR_ROOT: &str = "TEST_READY_PAIR_ROOT";
const PAIR_ORDER: &str = "TEST_READY_PAIR_ORDER";
const EVENT: [u8; 1] = [1];
const WAIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
enum ReadyOrder {
    AcknowledgedLast,
    NexusBindHeld,
    NexusEof,
    SwappedReplies,
    Direct,
    DropUntold,
}

impl ReadyOrder {
    fn from_environment() -> Self {
        let name = std::env::var(PAIR_ORDER).expect("fixture order");
        [
            Self::AcknowledgedLast,
            Self::NexusBindHeld,
            Self::NexusEof,
            Self::SwappedReplies,
            Self::Direct,
            Self::DropUntold,
        ]
        .into_iter()
        .find(|order| order.name() == name)
        .expect("defined fixture order")
    }

    fn name(self) -> &'static str {
        match self {
            Self::AcknowledgedLast => "ack",
            Self::NexusBindHeld => "bind-held",
            Self::NexusEof => "nexus-eof",
            Self::SwappedReplies => "swapped-replies",
            Self::Direct => "direct",
            Self::DropUntold => "drop-untold",
        }
    }
}

#[derive(Clone, Copy)]
enum FixtureExecutable {
    Launcher,
    Member(BootstrapMember),
}

impl FixtureExecutable {
    const ROLES: [Self; 3] = [
        Self::Launcher,
        Self::Member(BootstrapMember::Nexus),
        Self::Member(BootstrapMember::Translator),
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Launcher => "pair-fixture-launcher",
            Self::Member(BootstrapMember::Nexus) => "pair-fixture-nexus",
            Self::Member(BootstrapMember::Translator) => "pair-fixture-translator",
        }
    }

    fn path(self, directory: &Path) -> PathBuf {
        directory.join(self.name())
    }

    fn link(self, directory: &Path) -> PathBuf {
        let target = self.path(directory);
        std::os::unix::fs::symlink(std::env::current_exe().unwrap(), &target).unwrap();
        target
    }

    fn command(self, directory: &Path, order: ReadyOrder) -> Command {
        let mut command = Command::new(self.link(directory));
        command
            .env(PAIR_ROOT, directory)
            .env(PAIR_ORDER, order.name())
            .env_remove(NOTIFY_SOCKET)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        command
    }
}

struct ReadyFixture(PathBuf);

impl ReadyFixture {
    fn place(root: &Path) -> Place {
        Place {
            place_name: PlaceName("paired".into()),
            runtime: Runtime(root.join("run").to_string_lossy().into_owned()),
            state: State(root.join("state").to_string_lossy().into_owned()),
        }
    }

    fn launch(&self, address: Option<&OsStr>, order: ReadyOrder) -> TranslatorChild {
        compile_matrix(&Self::place(&self.0));
        for role in [BootstrapMember::Nexus, BootstrapMember::Translator] {
            FixtureExecutable::Member(role).link(&self.0);
        }
        let mut command = FixtureExecutable::Launcher.command(&self.0, order);
        if let Some(address) = address {
            command.env(NOTIFY_SOCKET, address);
        }
        TranslatorChild(command.spawn().expect("the launcher starts"))
    }
}

impl Drop for ReadyFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn dispatch() {
    let invoked = PathBuf::from(std::env::args_os().next().expect("executable name"));
    let Some(executable) = FixtureExecutable::ROLES
        .into_iter()
        .find(|role| invoked.file_name() == Some(OsStr::new(role.name())))
    else {
        return;
    };
    match executable {
        FixtureExecutable::Launcher => readiness_launcher(),
        FixtureExecutable::Member(member) => readiness_child(member),
    }
    std::process::exit(0);
}

pub(super) fn scenarios() -> impl IntoIterator<Item = libtest_mimic::Trial> {
    super::scenarios![
        pathname_readiness_waits_for_acknowledged,
        abstract_readiness_waits_while_nexus_binding_is_held,
        invalid_notification_address_is_reported_but_the_pair_serves,
        no_readiness_when_the_nexus_public_bind_fails,
        no_readiness_when_the_nexus_meta_bind_fails,
        a_truncated_bootstrap_on_a_real_socket_never_publishes,
        a_plain_bootstrap_socket_gets_one_nexus_reply_on_the_same_connection,
        a_dropped_bootstrap_duty_is_reported_once_without_a_reply,
        a_bootstrap_pipe_is_reported_but_the_nexus_keeps_serving,
        a_writable_bootstrap_file_is_reported_and_stays_unchanged,
        a_translator_reply_and_nexus_eof_do_not_make_the_pair_ready,
        both_wrong_role_replies_are_diagnosed_without_a_manager_address,
        a_missing_notification_receiver_is_reported_but_the_pair_keeps_serving,
    ]
}

fn readiness_launcher() {
    let root = PathBuf::from(std::env::var_os(PAIR_ROOT).expect("readiness launcher fixture root"));
    let place = ReadyFixture::place(&root);
    let pairing = Pairing::from_arguments(vec![
        shared_translator::encode(&place),
        FixtureExecutable::Member(BootstrapMember::Nexus)
            .path(&root)
            .to_string_lossy()
            .into_owned(),
        FixtureExecutable::Member(BootstrapMember::Translator)
            .path(&root)
            .to_string_lossy()
            .into_owned(),
        "2000".into(),
        "5".into(),
        "64".into(),
        "8".into(),
    ])
    .unwrap();
    Pairing::launch(pairing).expect("the launcher stops cleanly");
}

fn readiness_child(role: BootstrapMember) {
    assert!(
        std::env::var_os(NOTIFY_SOCKET).is_none(),
        "the manager address stays in the launcher"
    );
    let order = ReadyOrder::from_environment();
    if matches!(order, ReadyOrder::NexusEof | ReadyOrder::SwappedReplies) {
        scripted_replies(role, order);
    }
    if role == BootstrapMember::Translator {
        let Err(error) = PairedTranslator::run(PairedTranslator);
        panic!("translator stopped: {error}");
    }
    let root = PathBuf::from(std::env::var_os(PAIR_ROOT).unwrap());
    let startup = Bootstrapped::<Bootstrap>::read(std::io::stdin().lock()).unwrap();
    nix::unistd::close(0).unwrap();
    if matches!(order, ReadyOrder::DropUntold) {
        drop(startup);
        return;
    }
    let startup = startup.read_matrix::<Paired, Configuration>().unwrap();
    if matches!(order, ReadyOrder::NexusBindHeld) {
        await_permission(&root);
    }
    let bound = startup.bind_listeners().unwrap();
    if matches!(order, ReadyOrder::Direct) {
        remain_running();
    }
    let listeners = bound.listeners;
    let nexus = Arc::new(PairedNexus::from(bound.matrix));
    let lane = Arc::new(EmissionLane::new(
        listeners.paths().translator.clone(),
        admission(),
        |_| {},
    ));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    if matches!(order, ReadyOrder::AcknowledgedLast) {
        // The translator has dialed, but its real Listening exchange is not
        // served (and cannot be acknowledged) until the fixture releases it.
        let connection = listeners.accept_meta().unwrap();
        await_permission(&root);
        runtime.spawn(MetaConnection::<PairedNexus>::serve(
            connection,
            Arc::clone(&nexus),
            admission(),
            Arc::clone(&lane),
        ));
    }
    loop {
        let connection = listeners.accept_meta().unwrap();
        runtime.spawn(MetaConnection::<PairedNexus>::serve(
            connection,
            Arc::clone(&nexus),
            admission(),
            Arc::clone(&lane),
        ));
    }
}

fn await_permission(root: &Path) {
    let mut gate = UnixStream::connect(root.join("gate.sock")).unwrap();
    gate.set_read_timeout(Some(WAIT)).unwrap();
    let mut event = [0];
    gate.read_exact(&mut event).unwrap();
    assert_eq!(event, EVENT);
}

// Negative-protocol children retain no bootstrap handles once they have
// scripted their reply. Staying alive makes the launcher observe the socket,
// not a child exit that would stop the pair before it could read readiness.
fn scripted_replies(role: BootstrapMember, order: ReadyOrder) -> ! {
    let input = std::io::stdin();
    let mut outbound = File::from(input.as_fd().try_clone_to_owned().unwrap());
    let mut input = input.lock();
    let bootstrap = input.read_frame(FrameCapacity::default()).unwrap();
    match role {
        BootstrapMember::Nexus => {
            let _: Bootstrap = bootstrap.restored().unwrap();
        }
        BootstrapMember::Translator => {
            let _: TranslatorBootstrap = bootstrap.restored().unwrap();
        }
    }
    drop(input);
    nix::unistd::close(0).unwrap();

    let root = PathBuf::from(std::env::var_os(PAIR_ROOT).unwrap());
    let mut reply = match (role, order) {
        (BootstrapMember::Nexus, ReadyOrder::NexusEof) => None,
        (BootstrapMember::Nexus, ReadyOrder::SwappedReplies)
        | (BootstrapMember::Translator, ReadyOrder::NexusEof) => {
            Some(capture_translator_reply(ReadyFixture::place(&root)))
        }
        (BootstrapMember::Translator, ReadyOrder::SwappedReplies) => {
            let (_bound, reply) = start_nexus(&ReadyFixture::place(&root.join("receipt")));
            Some(reply)
        }
        _ => unreachable!("only negative scenarios route the members' replies"),
    };
    if let Some(reply) = &mut reply {
        io::copy(reply, &mut outbound).expect("relay the member's genuine reply");
    }
    drop(outbound);
    remain_running();
}

fn capture_translator_reply(place: Place) -> UnixStream {
    let (mut launcher, member) = UnixStream::pair().unwrap();
    launcher
        .send_bootstrap(&TranslatorBootstrap {
            place,
            admission: bootstrap_admission(),
            text_limits: TextLimits {
                node_limit: NodeLimit(64),
                depth_limit: DepthLimit(8),
            },
        })
        .unwrap();
    Bootstrapped::<TranslatorBootstrap>::read(member)
        .unwrap()
        .translator_acknowledged();
    launcher
}

fn remain_running() -> ! {
    loop {
        std::thread::park();
    }
}

fn readable(file: &impl AsFd) {
    let mut descriptors = [PollFd::new(file.as_fd(), PollFlags::POLLIN)];
    let timeout = PollTimeout::try_from(WAIT).unwrap();
    assert_eq!(
        poll(&mut descriptors, timeout).unwrap(),
        1,
        "startup event timed out"
    );
}

fn assert_receives_nothing(receiver: &UnixDatagram) {
    let error = receiver
        .recv(&mut [0; 64])
        .expect_err("premature or repeated READY");
    assert_eq!(error.kind(), ErrorKind::WouldBlock);
}

fn wait_for_launcher(launcher: &mut Child) -> std::process::ExitStatus {
    use rustix::process::{Pid, PidfdFlags, pidfd_open};

    if let Some(status) = launcher.try_wait().unwrap() {
        return status;
    }
    let pid = Pid::from_raw(i32::try_from(launcher.id()).unwrap()).unwrap();
    let exit = pidfd_open(pid, PidfdFlags::empty()).unwrap();
    readable(&exit);
    launcher.wait().unwrap()
}

fn stop_launcher(launcher: &mut Child) {
    let pid = Pid::from_raw(i32::try_from(launcher.id()).unwrap());
    kill(pid, ProcessSignal::SIGTERM).unwrap();
    assert!(wait_for_launcher(launcher).success());
}

fn call_meta_after_start(paths: &SocketPaths<Paired>) {
    let mut client = UnixStream::connect(&paths.meta_translator).unwrap();
    client.set_read_timeout(Some(WAIT)).unwrap();
    client
        .write_lane_frame(
            &Frame {
                lane: Lane::MetaText,
                kind: Kind::Request,
                payload: shared_translator::encode(&MetaQuery::Configure(7)).into_bytes(),
            },
            LIMIT,
        )
        .unwrap();
    assert_eq!(answer(&mut client), MetaAnswer::Configured(7));
    ended(&mut client);
}

pub(super) fn watch_runtime(runtime: &Path) -> Inotify {
    std::fs::create_dir_all(runtime).unwrap();
    let watch = Inotify::init(InitFlags::IN_CLOEXEC | InitFlags::IN_NONBLOCK).unwrap();
    watch.add_watch(runtime, AddWatchFlags::IN_CREATE).unwrap();
    watch
}

pub(super) fn await_socket(watch: &Inotify, path: &Path) {
    let deadline = Instant::now() + WAIT;
    loop {
        readable(watch);
        if watch
            .read_events()
            .unwrap()
            .iter()
            .any(|event| event.name.as_deref() == path.file_name())
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{} did not appear",
            path.display()
        );
    }
}

fn client_waits_for_pair(
    fixture: ReadyFixture,
    receiver: UnixDatagram,
    address: &OsStr,
    order: ReadyOrder,
) {
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    let watch = watch_runtime(paths.translator.parent().unwrap());
    let gate = UnixListener::bind(fixture.0.join("gate.sock")).unwrap();
    let mut launcher = fixture.launch(Some(address), order);
    await_socket(&watch, &paths.translator);

    readable(&gate);
    let (mut gate, _) = gate.accept().unwrap();
    gate.set_read_timeout(Some(WAIT)).unwrap();
    receiver
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    assert_receives_nothing(&receiver);
    match order {
        ReadyOrder::NexusBindHeld => {
            assert!(!paths.public.exists());
            assert!(!paths.meta.exists());
        }
        ReadyOrder::AcknowledgedLast => {
            assert!(paths.public.exists());
            assert!(paths.meta.exists());
        }
        _ => unreachable!("only real startup ordering uses the gate"),
    }
    gate.write_all(&EVENT).unwrap();

    receiver.set_read_timeout(Some(WAIT)).unwrap();
    let mut message = [0; 64];
    let read = receiver
        .recv(&mut message)
        .expect("the launcher reports readiness");
    assert_eq!(&message[..read], READY_DATAGRAM);
    for path in [&paths.public, &paths.meta, &paths.translator] {
        UnixStream::connect(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    }
    call_meta_after_start(&paths);
    stop_launcher(&mut launcher.0);
    receiver.set_nonblocking(true).unwrap();
    assert_receives_nothing(&receiver);
}

fn pathname_readiness_waits_for_acknowledged() {
    let fixture = ReadyFixture(fixture("ack-last"));
    let target = fixture.0.join("notify.sock");
    let receiver = UnixDatagram::bind(&target).unwrap();
    client_waits_for_pair(
        fixture,
        receiver,
        target.as_os_str(),
        ReadyOrder::AcknowledgedLast,
    );
}

fn abstract_readiness_waits_while_nexus_binding_is_held() {
    let fixture = ReadyFixture(fixture("bind-held"));
    let name = format!("paired-ready-{}", std::process::id());
    let address = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
    let receiver = UnixDatagram::bind_addr(&address).unwrap();
    client_waits_for_pair(
        fixture,
        receiver,
        OsStr::new(&format!("@{name}")),
        ReadyOrder::NexusBindHeld,
    );
}

fn invalid_notification_address_is_reported_but_the_pair_serves() {
    let fixture = ReadyFixture(fixture("invalid-notify"));
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    let gate = UnixListener::bind(fixture.0.join("gate.sock")).unwrap();
    let mut launcher = fixture.launch(
        Some(OsStr::new("relative.sock")),
        ReadyOrder::AcknowledgedLast,
    );
    readable(&gate);
    let (mut gate, _) = gate.accept().unwrap();
    gate.write_all(&EVENT).unwrap();
    call_meta_after_start(&paths);
    stop_launcher(&mut launcher.0);
    let mut reported = String::new();
    launcher
        .0
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut reported)
        .unwrap();
    assert!(
        reported.contains("ManagerAddressUnusable") && reported.contains("InvalidInput"),
        "{reported}"
    );
}

fn assert_failed_pair_sends_nothing(fixture: ReadyFixture) {
    let target = fixture.0.join("notify.sock");
    let receiver = UnixDatagram::bind(&target).unwrap();
    let mut launcher = fixture.launch(Some(target.as_os_str()), ReadyOrder::AcknowledgedLast);
    assert!(!wait_for_launcher(&mut launcher.0).success());
    receiver.set_nonblocking(true).unwrap();
    assert_receives_nothing(&receiver);
}

fn no_readiness_when_the_nexus_public_bind_fails() {
    let fixture = ReadyFixture(fixture("blocked-public"));
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    std::fs::create_dir_all(&paths.public).unwrap();
    assert_failed_pair_sends_nothing(fixture);
}

fn no_readiness_when_the_nexus_meta_bind_fails() {
    let fixture = ReadyFixture(fixture("blocked-meta"));
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    std::fs::create_dir_all(&paths.meta).unwrap();
    assert_failed_pair_sends_nothing(fixture);
}

fn a_truncated_bootstrap_on_a_real_socket_never_publishes() {
    let fixture = ReadyFixture(fixture("short-bootstrap"));
    let (mut socket, mut nexus, frame) = direct_nexus(&fixture, ReadyOrder::Direct);
    socket.write_all(&frame[..frame.len() - 1]).unwrap();
    socket.shutdown(Shutdown::Write).unwrap();
    assert!(!wait_for_launcher(&mut nexus.0).success());
    let mut reported = String::new();
    nexus
        .0
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut reported)
        .unwrap();
    assert!(reported.contains("UnexpectedEof"), "{reported}");
    assert_eq!(socket.read(&mut [0]).unwrap(), 0);
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    assert!(!paths.meta.exists() && !paths.public.exists());
}

fn a_plain_bootstrap_socket_gets_one_nexus_reply_on_the_same_connection() {
    let fixture = ReadyFixture(fixture("plain-socket"));
    let (mut socket, mut nexus, frame) = direct_nexus(&fixture, ReadyOrder::Direct);
    socket.write_all(&frame).unwrap();
    socket.shutdown(Shutdown::Write).unwrap();
    let reply = socket
        .read_frame(FrameCapacity::default())
        .unwrap()
        .restore_bootstrap_reply()
        .unwrap();
    assert_eq!(reply, BootstrapMember::Nexus);
    assert_eq!(socket.read(&mut [0]).unwrap(), 0, "exactly one reply");
    assert_both_nexus_sockets_listen(&fixture);
    nexus.0.kill().unwrap();
    wait_for_launcher(&mut nexus.0);
    assert!(reported(&mut nexus.0).is_empty(), "a reply was sent");
}

fn a_dropped_bootstrap_duty_is_reported_once_without_a_reply() {
    let fixture = ReadyFixture(fixture("dropped-duty"));
    let (mut socket, mut nexus, frame) = direct_nexus(&fixture, ReadyOrder::DropUntold);
    socket.write_all(&frame).unwrap();
    socket.shutdown(Shutdown::Write).unwrap();
    assert!(wait_for_launcher(&mut nexus.0).success());
    assert_eq!(socket.read(&mut [0]).unwrap(), 0, "no reply");
    assert_eq!(reported(&mut nexus.0), "ReplyDropped\n");
}

fn a_bootstrap_pipe_is_reported_but_the_nexus_keeps_serving() {
    let fixture = ReadyFixture(fixture("bootstrap-pipe"));
    let mut nexus = TranslatorChild(
        nexus_command(&fixture, ReadyOrder::Direct)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    nexus
        .0
        .stdin
        .take()
        .unwrap()
        .write_all(&bootstrap_frame(&fixture))
        .unwrap();
    assert_non_socket_report(&mut nexus.0, &fixture);
}

fn a_writable_bootstrap_file_is_reported_and_stays_unchanged() {
    let fixture = ReadyFixture(fixture("bootstrap-file"));
    let path = fixture.0.join("bootstrap");
    let frame = bootstrap_frame(&fixture);
    let mut file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    file.write_all(&frame).unwrap();
    file.rewind().unwrap();
    let mut nexus = TranslatorChild(
        nexus_command(&fixture, ReadyOrder::Direct)
            .stdin(Stdio::from(file))
            .spawn()
            .unwrap(),
    );
    assert_non_socket_report(&mut nexus.0, &fixture);
    assert_eq!(std::fs::read(path).unwrap(), frame);
}

fn assert_non_socket_report(nexus: &mut Child, fixture: &ReadyFixture) {
    let error = ExchangeError::from(std::io::Error::from(nix::errno::Errno::ENOTSOCK));
    let expected = format!("(ReplyNotSent, NexusListening, {error:?})\n");
    let mut seen = await_reports(nexus, &[&expected]);
    assert_both_nexus_sockets_listen(fixture);
    assert!(nexus.try_wait().unwrap().is_none());
    nexus.kill().unwrap();
    wait_for_launcher(nexus);
    seen.push_str(&reported(nexus));
    assert_eq!(
        seen, expected,
        "the attempt is not also reported as dropped"
    );
}

fn reported(child: &mut Child) -> String {
    let mut reported = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut reported)
        .unwrap();
    reported
}

fn assert_both_nexus_sockets_listen(fixture: &ReadyFixture) {
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    for path in [&paths.meta, &paths.public] {
        UnixStream::connect(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    }
}

fn direct_nexus(
    fixture: &ReadyFixture,
    order: ReadyOrder,
) -> (UnixStream, TranslatorChild, Vec<u8>) {
    let (socket, input) = UnixStream::pair().unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    let nexus = nexus_command(fixture, order)
        .stdin(Stdio::from(OwnedFd::from(input)))
        .spawn()
        .unwrap();
    (socket, TranslatorChild(nexus), bootstrap_frame(fixture))
}

fn nexus_command(fixture: &ReadyFixture, order: ReadyOrder) -> Command {
    compile_matrix(&ReadyFixture::place(&fixture.0));
    FixtureExecutable::Member(BootstrapMember::Nexus).command(&fixture.0, order)
}

pub(super) fn translator_command(directory: &Path) -> Command {
    FixtureExecutable::Member(BootstrapMember::Translator).command(directory, ReadyOrder::Direct)
}

fn bootstrap_frame(fixture: &ReadyFixture) -> Vec<u8> {
    Bootstrap {
        place: ReadyFixture::place(&fixture.0),
        admission: nexus_exchange::Admission {
            frame_deadline: nexus_exchange::FrameDeadline(2000),
            retry_delay: nexus_exchange::RetryDelay(5),
        },
    }
    .signalize()
    .unwrap()
    .framed(FrameCapacity::default())
    .unwrap()
}

fn a_translator_reply_and_nexus_eof_do_not_make_the_pair_ready() {
    let fixture = ReadyFixture(fixture("nexus-eof"));
    let target = fixture.0.join("notify.sock");
    let receiver = UnixDatagram::bind(&target).unwrap();
    let mut launcher = fixture.launch(Some(target.as_os_str()), ReadyOrder::NexusEof);
    await_reports(&mut launcher.0, &["MemberReplyRejected, Nexus, Ok(None)"]);
    receiver
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    assert_receives_nothing(&receiver);
    stop_launcher(&mut launcher.0);
    receiver.set_nonblocking(true).unwrap();
    assert_receives_nothing(&receiver);
}

fn both_wrong_role_replies_are_diagnosed_without_a_manager_address() {
    let fixture = ReadyFixture(fixture("swapped-replies"));
    let mut launcher = fixture.launch(None, ReadyOrder::SwappedReplies);
    await_reports(
        &mut launcher.0,
        &[
            "ManagerAddressUnusable",
            "MemberReplyRejected, Nexus, Ok(Some(Translator))",
            "MemberReplyRejected, Translator, Ok(Some(Nexus))",
        ],
    );
    stop_launcher(&mut launcher.0);
}

fn a_missing_notification_receiver_is_reported_but_the_pair_keeps_serving() {
    let fixture = ReadyFixture(fixture("no-notify-receiver"));
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    let gate = UnixListener::bind(fixture.0.join("gate.sock")).unwrap();
    let address = fixture.0.join("no-receiver.sock");
    let mut launcher = fixture.launch(Some(address.as_os_str()), ReadyOrder::AcknowledgedLast);
    readable(&gate);
    let (mut gate, _) = gate.accept().unwrap();
    gate.write_all(&EVENT).unwrap();
    await_reports(&mut launcher.0, &["ManagerNotificationFailed"]);
    call_meta_after_start(&paths);
    stop_launcher(&mut launcher.0);
}

fn await_reports(launcher: &mut Child, expected: &[&str]) -> String {
    let stderr = launcher.stderr.as_mut().unwrap();
    let mut reports = Vec::new();
    let deadline = Instant::now() + WAIT;
    while !expected
        .iter()
        .all(|item| String::from_utf8_lossy(&reports).contains(item))
    {
        let left = deadline.saturating_duration_since(Instant::now());
        let mut descriptors = [PollFd::new(stderr.as_fd(), PollFlags::POLLIN)];
        assert_eq!(
            poll(&mut descriptors, PollTimeout::try_from(left).unwrap()).unwrap(),
            1,
            "missing {expected:?}; saw {}",
            String::from_utf8_lossy(&reports)
        );
        let mut chunk = [0; 512];
        let count = stderr.read(&mut chunk).unwrap();
        assert!(
            count > 0,
            "launcher exited; saw {}",
            String::from_utf8_lossy(&reports)
        );
        reports.extend_from_slice(&chunk[..count]);
    }
    String::from_utf8(reports).unwrap()
}
