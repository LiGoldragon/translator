//! The pair launcher ends both its children when it is told to end, by
//! SIGTERM or SIGINT, and when either child ends. Told to end, it stops
//! cleanly and exits 0, also when the signal reaches its whole process group,
//! children and all, as systemd's stop does; a child that ends first is a
//! failure.
//!
//! This test binary is its own launcher: run with `TRANSLATOR_PAIR_LAUNCHER`
//! in its environment it launches a pair from its arguments, as a
//! translator's pair binary does; run without it, it runs each case against
//! a launcher of itself. Each child is a shell script that prints its process
//! identifier on the launcher's standard output and then sleeps, so the test
//! reads both identifiers as they are written; where the launcher is stopped
//! as it starts, its translator is this binary itself, run with no argument
//! as a pair's children are, which waits for its end with no shell's start
//! before it, since a shell that is starting can catch SIGTERM and go on.

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};

use nix::sys::signal::{Signal as ProcessSignal, kill, killpg};
use nix::unistd::Pid;
use shared_translator::placement::{Place, PlaceName, Runtime, State};
use translator_serving::{PairReading, PairRunning, Pairing};

const LAUNCHER: &str = "TRANSLATOR_PAIR_LAUNCHER";

fn main() -> ExitCode {
    if std::env::var_os(LAUNCHER).is_some() {
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        if arguments.is_empty() {
            waiting()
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
    for (name, nexus, stopped) in [
        (
            "a_launcher_stopped_with_its_whole_group_as_it_starts_stops_cleanly",
            "kill -TERM 0",
            true,
        ),
        (
            "a_nexus_that_ends_before_its_bootstrap_fails_the_launch",
            "exit 0",
            false,
        ),
    ] {
        starting(name, nexus, stopped);
        println!("test {name} ... ok");
    }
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
        let mut launched = Launched::start(&directory);
        match self {
            Case::Told(signal) => {
                kill(launcher_pid(&launched.launcher), signal).expect("the launcher is signalled");
            }
            Case::ToldTogether(signal) => {
                killpg(launcher_pid(&launched.launcher), signal).expect("the group is signalled");
            }
            Case::Ended(member) => {
                kill(launched.member(member), ProcessSignal::SIGKILL).expect("the child is killed");
            }
        }
        let status = launched.launcher.wait().expect("the launcher ends");
        let mut reported = String::new();
        launched
            .launcher
            .stderr
            .take()
            .expect("launcher stderr")
            .read_to_string(&mut reported)
            .expect("launcher stderr read");
        match self {
            Case::Told(_) | Case::ToldTogether(_) => {
                assert!(
                    status.success(),
                    "{name}: the stop is clean: {status} {reported}"
                );
                assert!(
                    reported.is_empty(),
                    "{name}: a clean stop says nothing: {reported}"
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
    /// Starts a launcher of this binary with a pair of sleeping scripts, and
    /// reads each child's process identifier as it prints it.
    fn start(directory: &Path) -> Self {
        let place = Place {
            place_name: PlaceName("counter".into()),
            runtime: Runtime(directory.join("runtime").to_string_lossy().into_owned()),
            state: State(directory.join("state").to_string_lossy().into_owned()),
        };
        let nexus = script(directory, "nexus");
        let translator = script(directory, "translator");
        let mut launcher = Command::new(std::env::current_exe().expect("this binary"))
            .process_group(0)
            .env(LAUNCHER, "1")
            .args([
                shared_translator::encode(&place),
                nexus.to_string_lossy().into_owned(),
                translator.to_string_lossy().into_owned(),
                "1000".into(),
                "4096".into(),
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

/// A launcher whose Nexus runs `nexus` as it starts, before its bootstrap is
/// read, and whose translator is this binary waiting: the launch is a clean
/// stop when `stopped`, and a failure otherwise; either way no process of its
/// group is left.
fn starting(name: &str, nexus: &str, stopped: bool) {
    let directory = fixture(name);
    let place = Place {
        place_name: PlaceName("counter".into()),
        runtime: Runtime(directory.join("runtime").to_string_lossy().into_owned()),
        state: State(directory.join("state").to_string_lossy().into_owned()),
    };
    let nexus = written(&directory, "nexus", &format!("#!/bin/sh\n{nexus}\n"));
    let this = std::env::current_exe().expect("this binary");
    let launcher = Command::new(&this)
        .process_group(0)
        .env(LAUNCHER, "1")
        .args([
            shared_translator::encode(&place),
            nexus.to_string_lossy().into_owned(),
            this.to_string_lossy().into_owned(),
            "1000".into(),
            "4096".into(),
            "5".into(),
            "64".into(),
            "8".into(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the launcher starts");
    let group = launcher_pid(&launcher);
    let ended = launcher.wait_with_output().expect("the launcher ends");
    let reported = String::from_utf8_lossy(&ended.stderr);
    assert_eq!(
        ended.status.success(),
        stopped,
        "{name}: {} {reported}",
        ended.status
    );
    assert!(
        killpg(group, None).is_err(),
        "{name}: no process of the pair's group is left"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// A child of a pair this binary launched: it waits until a signal's default
/// action ends it.
fn waiting() -> ! {
    loop {
        std::thread::park();
    }
}

fn launcher_pid(launcher: &Child) -> Pid {
    Pid::from_raw(i32::try_from(launcher.id()).expect("a pid"))
}

/// A child of the pair: a script that reports itself and sleeps.
fn script(directory: &Path, member: &str) -> PathBuf {
    written(
        directory,
        member,
        &format!("#!/bin/sh\necho {member} $$\nexec sleep 600\n"),
    )
}

/// A child of the pair: a script of `text`.
fn written(directory: &Path, member: &str, text: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = directory.join(member);
    std::fs::write(&path, text).expect("the script is written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("the script is executable");
    path
}

fn fixture(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("translator-launcher-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("fixture directory");
    directory
}
