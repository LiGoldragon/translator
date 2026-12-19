//! The pair launcher ends both its children when it is told to end, by
//! SIGTERM or SIGINT, and when either child ends. Told to end, it stops
//! cleanly and exits 0, also when the signal reaches its whole process group,
//! children and all, as systemd's stop does; a child that ends first is a
//! failure.
//!
//! This test binary is its own launcher: run with `TRANSLATOR_PAIR_LAUNCHER`
//! in its environment it launches a pair from its arguments, as a
//! translator's pair binary does; run without it, it runs each case against
//! a launcher of itself. Each child reads its typed bootstrap, reports its
//! process identifier, and waits for a signal. Role-named executable
//! symlinks also exercise a member that ends before reading and one that
//! stops the whole process group before reading.

use std::io::{BufRead, BufReader, Read};
use std::os::fd::AsFd;
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::Duration;

use nexus_exchange::ValueRestoring;
use nexus_serving::Bootstrap;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::signal::{SigSet, Signal as ProcessSignal, kill, killpg};
use nix::unistd::{Pid, getpgrp};
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use signal::{FrameCapacity, FrameReading};
use translator_serving::{NOTIFY_SOCKET, PairReading, PairRunning, Pairing, TranslatorBootstrap};

const LAUNCHER: &str = "TRANSLATOR_PAIR_LAUNCHER";
const BLOCK_TRANSLATOR_TERMINATE: &str = "TEST_PAIR_BLOCK_TRANSLATOR_TERMINATE";
const WAIT: Duration = Duration::from_secs(5);

fn main() -> ExitCode {
    if std::env::var_os(LAUNCHER).is_some() {
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        if arguments.is_empty() {
            return run_member();
        }
        return match Pairing::from_arguments(arguments).and_then(Pairing::launch) {
            Ok(_stopped) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    for (name, case) in [
        (
            "a_launcher_ended_by_sigterm_ends_its_pair",
            Case::Told(ProcessSignal::SIGTERM),
        ),
        (
            "a_launcher_ended_by_sigint_ends_its_pair",
            Case::Told(ProcessSignal::SIGINT),
        ),
        (
            "a_launcher_stopped_with_its_whole_group_by_sigterm_stops_cleanly",
            Case::ToldTogether(ProcessSignal::SIGTERM),
        ),
        (
            "a_launcher_stopped_by_sigterm_reaps_a_translator_blocking_sigterm",
            Case::ToldWithBlockedTerminate,
        ),
        (
            "a_nexus_that_ends_ends_its_translator",
            Case::Ended(Member::Nexus),
        ),
        (
            "a_translator_that_ends_ends_its_nexus",
            Case::Ended(Member::Translator),
        ),
    ] {
        case.run(name);
        println!("test {name} ... ok");
    }
    for (name, action) in [
        (
            "a_launcher_stopped_with_its_whole_group_as_it_starts_stops_cleanly",
            BeforeBootstrap::StopGroup,
        ),
        (
            "a_nexus_that_ends_before_its_bootstrap_fails_the_launch",
            BeforeBootstrap::Exit,
        ),
    ] {
        starting(name, action);
        println!("test {name} ... ok");
    }
    killed_launcher();
    println!("test a_launcher_killed_alone_ends_both_children ... ok");
    ExitCode::SUCCESS
}

#[derive(Clone, Copy)]
enum Member {
    Nexus,
    Translator,
}

/// What ends one launched pair.
#[derive(Clone, Copy)]
enum Case {
    /// The launcher is sent this signal.
    Told(ProcessSignal),
    /// The launcher's whole process group, its children with it, is sent
    /// this signal.
    ToldTogether(ProcessSignal),
    ToldWithBlockedTerminate,
    /// This child is killed.
    Ended(Member),
}

/// A launcher of this binary, and the children it reported.
struct Launched {
    launcher: Child,
    nexus: Pid,
    translator: Pid,
}

impl Case {
    fn run(self, name: &str) {
        let directory = fixture(name);
        let mut launched = Launched::start(&directory, self);
        match self {
            Case::Told(signal) => {
                kill(launcher_pid(&launched.launcher), signal).expect("the launcher is signalled");
            }
            Case::ToldWithBlockedTerminate => {
                kill(launcher_pid(&launched.launcher), ProcessSignal::SIGTERM)
                    .expect("the launcher is signalled");
            }
            Case::ToldTogether(signal) => {
                killpg(launcher_pid(&launched.launcher), signal).expect("the group is signalled");
            }
            Case::Ended(member) => {
                kill(launched.member(member), ProcessSignal::SIGKILL).expect("the child is killed");
            }
        }
        let status = wait_for_exit(&mut launched.launcher);
        let mut reported = String::new();
        launched
            .launcher
            .stderr
            .take()
            .expect("launcher stderr")
            .read_to_string(&mut reported)
            .expect("launcher stderr read");
        match self {
            Case::Told(_) | Case::ToldTogether(_) | Case::ToldWithBlockedTerminate => {
                assert!(
                    status.success(),
                    "{name}: the stop is clean: {status} {reported}"
                );
                assert!(
                    reported.lines().all(|line| {
                        line.starts_with("(ManagerAddressUnusable,")
                            || line.starts_with("(MemberReplyRejected,")
                    }),
                    "{name}: a clean stop reports no failure other than the fixture's absent readiness: {reported}"
                );
            }
            Case::Ended(member) => {
                assert!(!status.success(), "{name}: the launch ends in an error");
                let expected = match member {
                    Member::Nexus => "paired process ended: the Nexus, signal: 9 (SIGKILL)",
                    Member::Translator => {
                        "paired process ended: the translator, signal: 9 (SIGKILL)"
                    }
                };
                assert!(reported.contains(expected), "{name}: {reported}");
            }
        }
        for (member, pid) in [
            ("daemon", launched.nexus),
            ("translator", launched.translator),
        ] {
            assert!(
                !Path::new(&format!("/proc/{pid}")).exists(),
                "{name}: the {member} ends with its launcher"
            );
        }
        let _ = std::fs::remove_dir_all(&directory);
    }
}

impl Launched {
    /// Starts a launcher of this binary with a pair of its bootstrap readers, and
    /// reads each child's process identifier as it prints it.
    fn start(directory: &Path, case: Case) -> Self {
        let place = Place {
            place_name: PlaceName("counter".into()),
            runtime: Runtime(directory.join("runtime").to_string_lossy().into_owned()),
            state: State(directory.join("state").to_string_lossy().into_owned()),
        };
        let nexus = child(directory, "nexus");
        let translator = child(directory, "translator");
        let mut command = Command::new(std::env::current_exe().expect("this binary"));
        command
            .process_group(0)
            .env(LAUNCHER, "1")
            .env_remove(NOTIFY_SOCKET);
        if matches!(case, Case::ToldWithBlockedTerminate) {
            command.env(BLOCK_TRANSLATOR_TERMINATE, "1");
        } else {
            command.env_remove(BLOCK_TRANSLATOR_TERMINATE);
        }
        let mut launcher = command
            .args([
                shared_translator::encode(&place),
                nexus.to_string_lossy().into_owned(),
                translator.to_string_lossy().into_owned(),
                "1000".into(),
                "5".into(),
                "64".into(),
                "8".into(),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the launcher starts");
        let mut lines = BufReader::new(launcher.stdout.take().expect("launcher stdout")).lines();
        let (mut nexus, mut translator) = (None, None);
        while nexus.is_none() || translator.is_none() {
            let line = lines
                .next()
                .expect("each child reports itself")
                .expect("a report line");
            let (member, pid) = line.split_once(' ').expect("a member and its pid");
            let pid = Pid::from_raw(pid.parse().expect("a pid"));
            match member {
                "nexus" => nexus = Some(pid),
                "translator" => translator = Some(pid),
                other => panic!("an unknown member reported: {other}"),
            }
        }
        Self {
            launcher,
            nexus: nexus.expect("the Nexus reported"),
            translator: translator.expect("the translator reported"),
        }
    }

    fn member(&self, member: Member) -> Pid {
        match member {
            Member::Nexus => self.nexus,
            Member::Translator => self.translator,
        }
    }
}

/// Kill only the launcher. Pidfds witness both exact children exiting
/// without needing their adoption and reaping by PID 1 to have finished.
fn killed_launcher() {
    use rustix::process::{PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

    let directory = fixture("killed");
    let mut launched = Launched::start(&directory, Case::Ended(Member::Nexus));
    let children = [launched.nexus, launched.translator].map(|pid| {
        pidfd_open(
            rustix::process::Pid::from_raw(pid.as_raw()).expect("child PID"),
            PidfdFlags::empty(),
        )
        .expect("child pidfd")
    });
    // One child is stopped, so it cannot cooperate in its own shutdown.
    pidfd_send_signal(&children[0], Signal::STOP).expect("stop the Nexus");
    launched.launcher.kill().expect("kill only the launcher");
    let status = launched.launcher.wait().expect("launcher ended");
    assert_eq!(status.signal(), Some(ProcessSignal::SIGKILL as i32));
    let timeout = PollTimeout::try_from(WAIT).expect("poll timeout");
    let exited = children
        .iter()
        .map(|child| {
            let mut event = [PollFd::new(child.as_fd(), PollFlags::POLLIN)];
            let observed = poll(&mut event, timeout).is_ok_and(|ready| ready > 0)
                && event[0].revents().is_some_and(|events| {
                    events.intersects(PollFlags::POLLIN | PollFlags::POLLHUP)
                });
            if !observed {
                let _ = pidfd_send_signal(child, Signal::KILL);
            }
            observed
        })
        .collect::<Vec<_>>();
    std::fs::remove_dir_all(&directory).expect("fixture cleanup");
    assert_eq!(exited, [true, true], "the kernel ends both children");
}

#[derive(Clone, Copy)]
enum BeforeBootstrap {
    StopGroup,
    Exit,
}

impl BeforeBootstrap {
    fn executable(self) -> &'static str {
        match self {
            Self::StopGroup => "stop-before-bootstrap",
            Self::Exit => "exit-before-bootstrap",
        }
    }
}

/// Stop or end the Nexus before it reads the bootstrap.
fn starting(name: &str, action: BeforeBootstrap) {
    let directory = fixture(name);
    let place = Place {
        place_name: PlaceName("counter".into()),
        runtime: Runtime(directory.join("runtime").to_string_lossy().into_owned()),
        state: State(directory.join("state").to_string_lossy().into_owned()),
    };
    let nexus = child(&directory, action.executable());
    let this = std::env::current_exe().expect("this binary");
    let mut launcher = Command::new(&this)
        .process_group(0)
        .env(LAUNCHER, "1")
        .env_remove(NOTIFY_SOCKET)
        .args([
            shared_translator::encode(&place),
            nexus.to_string_lossy().into_owned(),
            this.to_string_lossy().into_owned(),
            "1000".into(),
            "5".into(),
            "64".into(),
            "8".into(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the launcher starts");
    let group = launcher_pid(&launcher);
    wait_for_exit(&mut launcher);
    let ended = launcher.wait_with_output().expect("the launcher ends");
    let reported = String::from_utf8_lossy(&ended.stderr);
    assert_eq!(
        ended.status.success(),
        matches!(action, BeforeBootstrap::StopGroup),
        "{name}: {} {reported}",
        ended.status
    );
    assert!(
        killpg(group, None).is_err(),
        "{name}: no process of the pair's group is left"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

fn wait_for_exit(launcher: &mut Child) -> std::process::ExitStatus {
    use rustix::process::{Pid, PidfdFlags, pidfd_open};

    let pid = Pid::from_raw(i32::try_from(launcher.id()).unwrap()).unwrap();
    let exit = pidfd_open(pid, PidfdFlags::empty()).unwrap();
    let mut event = [PollFd::new(exit.as_fd(), PollFlags::POLLIN)];
    let ready = poll(&mut event, PollTimeout::try_from(WAIT).unwrap()).unwrap();
    if ready == 0 {
        let _ = launcher.kill();
        let _ = launcher.wait();
        panic!("launcher did not stop and reap both members");
    }
    assert!(event[0].revents().unwrap().contains(PollFlags::POLLIN));
    launcher.wait().unwrap()
}

fn waiting() -> ! {
    loop {
        std::thread::park();
    }
}

fn launcher_pid(launcher: &Child) -> Pid {
    Pid::from_raw(i32::try_from(launcher.id()).expect("a pid"))
}

/// The child names which typed bootstrap it is to read through its symlink.
fn child(directory: &Path, member: &str) -> PathBuf {
    let path = directory.join(member);
    let this = std::env::current_exe().expect("this binary");
    std::os::unix::fs::symlink(this, &path).expect("child symlink");
    path
}

fn run_member() -> ExitCode {
    let executable = std::env::args_os().next().expect("executable");
    let role = Path::new(&executable)
        .file_name()
        .and_then(|name| name.to_str());
    if role == Some(BeforeBootstrap::Exit.executable()) {
        return ExitCode::SUCCESS;
    }
    if role == Some(BeforeBootstrap::StopGroup.executable()) {
        killpg(getpgrp(), ProcessSignal::SIGTERM).expect("stop the group's launcher");
        waiting();
    }
    let Some(member @ ("nexus" | "translator")) = role else {
        waiting();
    };
    if member == "translator" && std::env::var_os(BLOCK_TRANSLATOR_TERMINATE).is_some() {
        let mut signals = SigSet::empty();
        signals.add(ProcessSignal::SIGTERM);
        signals
            .thread_block()
            .expect("block SIGTERM before reporting");
    }
    // These lifecycle probes check the launcher sent the right bytes. They
    // deliberately do not start either server or take on its reply duty.
    let frame = std::io::stdin()
        .lock()
        .read_frame(FrameCapacity::default())
        .expect("bootstrap frame");
    nix::unistd::close(0).unwrap();
    let (place, admission) = if member == "nexus" {
        let Bootstrap { place, admission } = frame.restored().expect("Nexus Bootstrap");
        (place, admission)
    } else {
        let TranslatorBootstrap {
            place,
            admission,
            text_limits,
        } = frame.restored().expect("Translator Bootstrap");
        assert_eq!(text_limits.node_limit.0, 64);
        assert_eq!(text_limits.depth_limit.0, 8);
        (place, admission)
    };
    assert_eq!(place.place_name.0, "counter");
    assert_eq!(admission.frame_deadline.0, 1000);
    assert_eq!(admission.retry_delay.0, 5);
    println!("{member} {}", std::process::id());
    waiting()
}

fn fixture(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("translator-launcher-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("fixture directory");
    directory
}
