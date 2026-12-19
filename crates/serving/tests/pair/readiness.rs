//! Private multi-process readiness fixture, using the real pair launcher,
//! translator, and Nexus meta serving.

use super::{
    LIMIT, MetaAnswer, MetaQuery, Paired, PairedNexus, PairedTranslator, TranslatorChild,
    admission, answer, ended, fixture,
};
use nexus_exchange::ValueRestoring;
use nexus_exchange::lane::{Frame, Kind, Lane, LaneWriting};
use nexus_serving::{
    Bootstrap, BootstrapReply, Bootstrapped, EmissionLane, Listening, MetaConnection, MetaServing,
    SocketPaths,
};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use nix::sys::signal::{Signal as ProcessSignal, kill};
use nix::unistd::Pid;
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use signal::{Framable, FrameCapacity, FrameReading, FrameWriting, Signalizable};
use std::ffi::OsStr;
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::fd::{AsFd, OwnedFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{SocketAddr, UnixDatagram, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use translator_serving::{
    NOTIFY_SOCKET, PairReading, PairRunning, Pairing, READY_DATAGRAM, TranslatorBootstrap,
    TranslatorRunning,
};

const PAIR_ROOT: &str = "TEST_READY_PAIR_ROOT";
const PAIR_ORDER: &str = "TEST_READY_PAIR_ORDER";
const PAIR_ROLE: &str = "TEST_READY_PAIR_ROLE";
const EVENT: [u8; 1] = [1];
const WAIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
enum ReadyOrder {
    AcknowledgedLast,
    NexusPublicLast,
    NexusEof,
    SwappedReplies,
    Direct,
}

impl ReadyOrder {
    fn name(self) -> &'static str {
        match self {
            Self::AcknowledgedLast => "ack",
            Self::NexusPublicLast => "public",
            Self::NexusEof => "nexus-eof",
            Self::SwappedReplies => "swapped-replies",
            Self::Direct => "direct",
        }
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
        let executable = std::env::current_exe().unwrap();
        for role in ["nexus", "translator"] {
            let path = self.0.join(role);
            std::fs::write(
                &path,
                format!(
                    "#!/bin/sh\nexport {PAIR_ROLE}={role}\nexec '{}' --exact readiness::readiness_child --ignored --nocapture\n",
                    executable.display()
                ),
            )
            .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut command = Command::new(executable);
        command
            .args([
                "--exact",
                "readiness::readiness_launcher",
                "--ignored",
                "--nocapture",
            ])
            .env(PAIR_ROOT, &self.0)
            .env(PAIR_ORDER, order.name());
        if let Some(address) = address {
            command.env(NOTIFY_SOCKET, address);
        } else {
            command.env_remove(NOTIFY_SOCKET);
        }
        TranslatorChild(
            command
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .expect("the launcher starts"),
        )
    }
}

impl Drop for ReadyFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "subprocess entry point; the readiness scenarios run it explicitly"]
fn readiness_launcher() {
    let root = PathBuf::from(std::env::var_os(PAIR_ROOT).expect("readiness launcher fixture root"));
    let place = ReadyFixture::place(&root);
    let pairing = Pairing::from_arguments(vec![
        shared_translator::encode(&place),
        root.join("nexus").to_string_lossy().into_owned(),
        root.join("translator").to_string_lossy().into_owned(),
        "2000".into(),
        "5".into(),
        "64".into(),
        "8".into(),
    ])
    .unwrap();
    Pairing::launch(pairing).expect("the launcher stops cleanly");
}

#[test]
#[ignore = "subprocess entry point; the readiness scenarios run it explicitly"]
fn readiness_child() {
    let role = std::env::var(PAIR_ROLE).expect("readiness member fixture role");
    assert!(
        std::env::var_os(NOTIFY_SOCKET).is_none(),
        "the manager address stays in the launcher"
    );
    let order = std::env::var(PAIR_ORDER).unwrap();
    if order == ReadyOrder::NexusEof.name() || order == ReadyOrder::SwappedReplies.name() {
        scripted_replies(&role, &order);
    }
    if role == "translator" {
        let Err(error) = PairedTranslator::run(PairedTranslator);
        panic!("translator stopped: {error}");
    }
    assert_eq!(role, "nexus");
    let root = PathBuf::from(std::env::var_os(PAIR_ROOT).unwrap());
    let startup = Bootstrapped::<Bootstrap>::read(std::io::stdin().lock()).unwrap();
    nix::unistd::close(0).unwrap();
    let listeners = startup.bind_listeners::<Paired>().unwrap();
    if order == ReadyOrder::Direct.name() {
        listeners.publish_public(listeners.stage_public().unwrap());
        remain_running();
    }
    let publish_last = order == ReadyOrder::NexusPublicLast.name();
    if !publish_last {
        listeners.publish_public(listeners.stage_public().unwrap());
    }

    // Admit the translator's real Listening exchange, but let the fixture
    // hold the acknowledgement until the waiting client asks it to proceed.
    let startup = listeners.accept_meta().unwrap();
    let mut gate = UnixStream::connect(root.join("gate.sock")).unwrap();
    gate.set_read_timeout(Some(WAIT)).unwrap();
    gate.read_exact(&mut [0]).unwrap();
    let (acknowledged, receipt) = mpsc::channel();
    let lane = Arc::new(EmissionLane::new(
        listeners.paths().translator.clone(),
        admission(),
        move |_| {
            let _ = acknowledged.send(());
        },
    ));
    let nexus = Arc::new(PairedNexus::default());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.spawn(MetaConnection::<PairedNexus>::serve(
        startup,
        Arc::clone(&nexus),
        admission(),
        Arc::clone(&lane),
    ));
    receipt.recv_timeout(WAIT).unwrap();
    if publish_last {
        gate.write_all(&EVENT).unwrap();
        gate.read_exact(&mut [0]).unwrap();
        listeners.publish_public(listeners.stage_public().unwrap());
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

// Negative-protocol children retain no bootstrap handles once they have
// scripted their reply. Staying alive makes the launcher observe the socket,
// not a child exit that would stop the pair before it could read readiness.
fn scripted_replies(role: &str, order: &str) -> ! {
    let input = std::io::stdin();
    let mut outbound = File::from(input.as_fd().try_clone_to_owned().unwrap());
    let mut input = input.lock();
    if role == "nexus" {
        let _ = Bootstrapped::<Bootstrap>::read(&mut input).unwrap();
    } else {
        let _ = Bootstrapped::<TranslatorBootstrap>::read(&mut input).unwrap();
    }
    drop(input);
    nix::unistd::close(0).unwrap();
    let reply = match (role, order == ReadyOrder::NexusEof.name()) {
        ("nexus", true) => None,
        ("nexus", false) => Some(BootstrapReply::TranslatorAcknowledged),
        ("translator", true) => Some(BootstrapReply::TranslatorAcknowledged),
        ("translator", false) => Some(BootstrapReply::NexusListening),
        _ => unreachable!(),
    };
    if let Some(reply) = reply {
        outbound
            .write_frame(&reply.signalize().unwrap(), FrameCapacity::default())
            .unwrap();
    }
    drop(outbound);
    remain_running();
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
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(status) = launcher.try_wait().unwrap() {
            return status;
        }
        assert!(Instant::now() < deadline, "launcher did not exit");
        std::thread::sleep(Duration::from_millis(5));
    }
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

fn client_waits_for_pair(
    fixture: ReadyFixture,
    receiver: UnixDatagram,
    address: &OsStr,
    order: ReadyOrder,
) {
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    let runtime = paths.translator.parent().unwrap();
    std::fs::create_dir_all(runtime).unwrap();
    let watch = Inotify::init(InitFlags::IN_CLOEXEC | InitFlags::IN_NONBLOCK).unwrap();
    watch.add_watch(runtime, AddWatchFlags::IN_CREATE).unwrap();
    let gate = UnixListener::bind(fixture.0.join("gate.sock")).unwrap();
    let mut launcher = fixture.launch(Some(address), order);
    let deadline = Instant::now() + WAIT;
    loop {
        readable(&watch);
        if watch
            .read_events()
            .unwrap()
            .iter()
            .any(|event| event.name.as_deref() == paths.translator.file_name())
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "translator socket did not appear"
        );
    }

    readable(&gate);
    let (mut gate, _) = gate.accept().unwrap();
    gate.set_read_timeout(Some(WAIT)).unwrap();
    receiver
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    assert_receives_nothing(&receiver);
    gate.write_all(&EVENT).unwrap();
    if matches!(order, ReadyOrder::NexusPublicLast) {
        let mut acknowledged = [0];
        gate.read_exact(&mut acknowledged).unwrap();
        assert_eq!(acknowledged, EVENT);
        assert!(!paths.public.exists());
        assert_receives_nothing(&receiver);
        gate.write_all(&EVENT).unwrap();
    }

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

#[test]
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

#[test]
fn abstract_readiness_waits_for_the_last_nexus_socket() {
    let fixture = ReadyFixture(fixture("public-last"));
    let name = format!("paired-ready-{}", std::process::id());
    let address = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
    let receiver = UnixDatagram::bind_addr(&address).unwrap();
    client_waits_for_pair(
        fixture,
        receiver,
        OsStr::new(&format!("@{name}")),
        ReadyOrder::NexusPublicLast,
    );
}

#[test]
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

#[test]
fn no_readiness_when_the_nexus_public_bind_fails() {
    let fixture = ReadyFixture(fixture("blocked-public"));
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    std::fs::create_dir_all(&paths.public).unwrap();
    assert_failed_pair_sends_nothing(fixture);
}

#[test]
fn no_readiness_when_the_nexus_meta_bind_fails() {
    let fixture = ReadyFixture(fixture("blocked-meta"));
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    std::fs::create_dir_all(&paths.meta).unwrap();
    assert_failed_pair_sends_nothing(fixture);
}

#[test]
fn a_truncated_bootstrap_on_a_real_socket_never_publishes() {
    let fixture = ReadyFixture(fixture("short-bootstrap"));
    let (mut socket, mut nexus, frame) = direct_nexus(&fixture);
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

#[test]
fn a_plain_bootstrap_socket_gets_one_nexus_reply_on_the_same_connection() {
    let fixture = ReadyFixture(fixture("plain-socket"));
    let (mut socket, _nexus, frame) = direct_nexus(&fixture);
    socket.write_all(&frame).unwrap();
    socket.shutdown(Shutdown::Write).unwrap();
    let reply: BootstrapReply = socket
        .read_frame(FrameCapacity::default())
        .unwrap()
        .restored()
        .unwrap();
    assert_eq!(reply, BootstrapReply::NexusListening);
    assert_eq!(socket.read(&mut [0]).unwrap(), 0, "exactly one reply");
    assert_both_nexus_sockets_listen(&fixture);
}

#[test]
fn a_bootstrap_pipe_is_reported_but_the_nexus_keeps_serving() {
    let fixture = ReadyFixture(fixture("bootstrap-pipe"));
    let mut nexus = TranslatorChild(
        nexus_command(&fixture)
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
    await_reports(
        &mut nexus.0,
        &["ReplyNotSent, NexusListening", "NotConnected"],
    );
    assert_both_nexus_sockets_listen(&fixture);
    assert!(nexus.0.try_wait().unwrap().is_none());
}

fn assert_both_nexus_sockets_listen(fixture: &ReadyFixture) {
    let paths = SocketPaths::<Paired>::from(&ReadyFixture::place(&fixture.0));
    for path in [&paths.meta, &paths.public] {
        UnixStream::connect(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    }
}

fn direct_nexus(fixture: &ReadyFixture) -> (UnixStream, TranslatorChild, Vec<u8>) {
    let (socket, input) = UnixStream::pair().unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    let nexus = nexus_command(fixture)
        .stdin(Stdio::from(OwnedFd::from(input)))
        .spawn()
        .unwrap();
    (socket, TranslatorChild(nexus), bootstrap_frame(fixture))
}

fn nexus_command(fixture: &ReadyFixture) -> Command {
    let mut command = direct_member("nexus");
    command.env(PAIR_ROOT, &fixture.0);
    command
}

pub(super) fn translator_command() -> Command {
    direct_member("translator")
}

fn direct_member(role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "readiness::readiness_child",
            "--ignored",
            "--nocapture",
        ])
        .env(PAIR_ROLE, role)
        .env(PAIR_ORDER, ReadyOrder::Direct.name())
        .env_remove(NOTIFY_SOCKET)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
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

#[test]
fn a_translator_reply_and_nexus_eof_do_not_make_the_pair_ready() {
    let fixture = ReadyFixture(fixture("nexus-eof"));
    let target = fixture.0.join("notify.sock");
    let receiver = UnixDatagram::bind(&target).unwrap();
    let mut launcher = fixture.launch(Some(target.as_os_str()), ReadyOrder::NexusEof);
    await_reports(
        &mut launcher.0,
        &["MemberReplyRejected, NexusListening, Ok(None)"],
    );
    receiver
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    assert_receives_nothing(&receiver);
    stop_launcher(&mut launcher.0);
    receiver.set_nonblocking(true).unwrap();
    assert_receives_nothing(&receiver);
}

#[test]
fn both_wrong_role_replies_are_diagnosed_without_a_manager_address() {
    let fixture = ReadyFixture(fixture("swapped-replies"));
    let mut launcher = fixture.launch(None, ReadyOrder::SwappedReplies);
    await_reports(
        &mut launcher.0,
        &[
            "ManagerAddressUnusable",
            "MemberReplyRejected, NexusListening, Ok(Some(TranslatorAcknowledged))",
            "MemberReplyRejected, TranslatorAcknowledged, Ok(Some(NexusListening))",
        ],
    );
    stop_launcher(&mut launcher.0);
}

#[test]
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

fn await_reports(launcher: &mut Child, expected: &[&str]) {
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
}
