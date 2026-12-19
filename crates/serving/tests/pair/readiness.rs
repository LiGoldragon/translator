//! Private multi-process readiness fixture, using the real pair launcher,
//! translator, and Nexus meta serving.

use super::{
    LIMIT, MetaAnswer, MetaQuery, Paired, PairedNexus, PairedTranslator, TranslatorChild,
    admission, answer, ended, fixture,
};
use nexus_exchange::lane::{Frame, Kind, Lane, LaneWriting};
use nexus_serving::{
    Bootstrap, BootstrapReading, BootstrapReturn, BootstrapReturning, EmissionLane, Listeners,
    Listening, MetaConnection, MetaServing, SocketPaths,
};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use nix::sys::signal::{Signal as ProcessSignal, kill};
use nix::unistd::Pid;
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use std::ffi::OsStr;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsFd;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{SocketAddr, UnixDatagram, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use translator_serving::{
    NOTIFY_SOCKET, PairReading, PairRunning, Pairing, READY_DATAGRAM, TranslatorRunning,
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
}

impl ReadyOrder {
    fn name(self) -> &'static str {
        match self {
            Self::AcknowledgedLast => "ack",
            Self::NexusPublicLast => "public",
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

    fn launch(&self, address: &OsStr, order: ReadyOrder) -> TranslatorChild {
        let executable = std::env::current_exe().unwrap();
        for role in ["nexus", "translator"] {
            let path = self.0.join(role);
            // A failure case can supply its own Nexus executable.
            if !path.exists() {
                std::fs::write(
                    &path,
                    format!(
                        "#!/bin/sh\nexport {PAIR_ROLE}={role}\nexec '{}' --exact readiness::readiness_child --nocapture\n",
                        executable.display()
                    ),
                )
                .unwrap();
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        TranslatorChild(
            Command::new(executable)
                .args(["--exact", "readiness::readiness_launcher", "--nocapture"])
                .env(PAIR_ROOT, &self.0)
                .env(PAIR_ORDER, order.name())
                .env(NOTIFY_SOCKET, address)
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
fn readiness_launcher() {
    let Some(root) = std::env::var_os(PAIR_ROOT).map(PathBuf::from) else {
        return;
    };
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
fn readiness_child() {
    let Ok(role) = std::env::var(PAIR_ROLE) else {
        return;
    };
    assert!(
        std::env::var_os(NOTIFY_SOCKET).is_none(),
        "the manager address stays in the launcher"
    );
    if role == "translator" {
        let Err(error) = PairedTranslator::run(PairedTranslator);
        panic!("translator stopped: {error}");
    }
    assert_eq!(role, "nexus");
    let root = PathBuf::from(std::env::var_os(PAIR_ROOT).unwrap());
    let order = std::env::var(PAIR_ORDER).unwrap();
    let input = std::io::stdin();
    let reply = BootstrapReturn::from_bootstrap_channel(&input).unwrap();
    let bootstrap = Bootstrap::read_bootstrap(input.lock()).unwrap();
    let reply = reply.expect("the launcher supplied a return channel");
    let listeners = Listeners::<Paired>::bind(&bootstrap.place, admission()).unwrap();
    let held = if order == ReadyOrder::AcknowledgedLast.name() {
        reply
            .report(listeners.publish_public(listeners.stage_public().unwrap()))
            .unwrap();
        None
    } else {
        Some(reply)
    };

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
    if let Some(reply) = held {
        gate.write_all(&EVENT).unwrap();
        gate.read_exact(&mut [0]).unwrap();
        reply
            .report(listeners.publish_public(listeners.stage_public().unwrap()))
            .unwrap();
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
    let mut launcher = fixture.launch(address, order);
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
    let mut launcher = fixture.launch(OsStr::new("relative.sock"), ReadyOrder::AcknowledgedLast);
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
        reported.contains(&format!("invalid {NOTIFY_SOCKET}")),
        "{reported}"
    );
}

fn assert_failed_pair_sends_nothing(fixture: ReadyFixture) {
    let target = fixture.0.join("notify.sock");
    let receiver = UnixDatagram::bind(&target).unwrap();
    let mut launcher = fixture.launch(target.as_os_str(), ReadyOrder::AcknowledgedLast);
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
fn no_readiness_when_the_nexus_bootstrap_is_incomplete() {
    let fixture = ReadyFixture(fixture("short-bootstrap"));
    let path = fixture.0.join("nexus");
    let executable = std::env::current_exe().unwrap();
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nexport {PAIR_ROLE}=nexus\nexec '{}' --exact readiness::readiness_child --nocapture </dev/null\n",
            executable.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_failed_pair_sends_nothing(fixture);
}
