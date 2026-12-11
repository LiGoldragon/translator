use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use translator_contract::{
    Argument, Arguments, Bounds, Emittable, OutputLimit, ProcessCall, ProcessOutcome, Program,
    Returned, Timeout, Unfinished, Unstarted,
};

fn bounds(timeout: Duration, limit: i64) -> Bounds {
    Bounds {
        timeout: Timeout(i64::try_from(timeout.as_millis()).expect("test timeout")),
        output_limit: OutputLimit(limit),
    }
}

fn shell(script: &str, bounds: Bounds) -> ProcessOutcome {
    ProcessCall {
        program: Program("/bin/sh".into()),
        arguments: Arguments(vec![Argument("-c".into()), Argument(script.into())]),
        bounds,
    }
    .emit()
}

fn returned(outcome: ProcessOutcome) -> Returned {
    match outcome {
        ProcessOutcome::Returned(returned) => returned,
        other => panic!("the program returned nothing: {other:?}"),
    }
}

#[test]
fn captures_both_streams_within_one_joint_limit() {
    let returned = returned(shell(
        "printf out; printf err >&2",
        bounds(Duration::from_secs(2), 6),
    ));
    assert!(returned.status.success());
    assert_eq!(returned.stdout, b"out");
    assert_eq!(returned.stderr, b"err");
}

#[test]
fn rapid_child_exit_still_drains_stderr() {
    for _ in 0..64 {
        let returned = returned(shell(
            "printf refusal >&2; exit 7",
            bounds(Duration::from_secs(2), 64),
        ));
        assert_eq!(returned.status.code(), Some(7));
        assert_eq!(returned.stderr, b"refusal");
    }
}

#[test]
fn output_larger_than_one_read_is_kept_whole() {
    let returned = returned(shell(
        "head -c 300000 /dev/zero",
        bounds(Duration::from_secs(5), 300_000),
    ));
    assert!(returned.status.success());
    assert_eq!(returned.stdout.len(), 300_000);
}

#[test]
fn a_program_that_closes_its_pipes_and_runs_on_is_waited_out() {
    let started = Instant::now();
    let returned = returned(shell(
        "exec >&- 2>&-; sleep 0.2; exit 3",
        bounds(Duration::from_secs(5), 16),
    ));
    assert_eq!(returned.status.code(), Some(3));
    assert!(started.elapsed() >= Duration::from_millis(200));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn crossing_joint_limit_kills_and_reaps_group() {
    let started = Instant::now();
    let outcome = shell(
        "printf 12345; printf 67890 >&2; sleep 30",
        bounds(Duration::from_secs(5), 9),
    );
    assert!(matches!(
        outcome,
        ProcessOutcome::Unfinished(Unfinished::OutputLimit)
    ));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn deadline_kills_group_with_background_child_holding_pipes() {
    let started = Instant::now();
    let outcome = shell("sleep 30 & wait", bounds(Duration::from_millis(50), 1024));
    assert!(matches!(
        outcome,
        ProcessOutcome::Unfinished(Unfinished::Deadline)
    ));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_program_that_does_not_start_is_told_from_one_that_ran() {
    let outcome = ProcessCall {
        program: Program("/definitely/not/a/program".into()),
        arguments: Arguments(Vec::new()),
        bounds: bounds(Duration::from_secs(1), 1),
    }
    .emit();
    assert!(matches!(
        outcome,
        ProcessOutcome::Unstarted(Unstarted::Spawn(_))
    ));
}

#[test]
fn bounds_that_name_no_end_or_no_output_call_nothing() {
    for bounds in [
        Bounds {
            timeout: Timeout(0),
            output_limit: OutputLimit(1),
        },
        Bounds {
            timeout: Timeout(-1),
            output_limit: OutputLimit(1),
        },
        Bounds {
            timeout: Timeout(1000),
            output_limit: OutputLimit(0),
        },
    ] {
        let outcome = shell("exit 0", bounds);
        assert!(matches!(
            outcome,
            ProcessOutcome::Unstarted(Unstarted::Bounds)
        ));
    }
}

#[test]
fn termination_leaves_a_process_outside_the_owned_group_alive() {
    struct Sentinel(Child);
    impl Drop for Sentinel {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let mut command = Command::new("sleep");
    command.arg("30").process_group(0);
    let mut sentinel = Sentinel(command.spawn().expect("start outside sentinel"));
    let outcome = shell("sleep 30 & wait", bounds(Duration::from_millis(50), 1024));

    assert!(matches!(
        outcome,
        ProcessOutcome::Unfinished(Unfinished::Deadline)
    ));
    assert!(sentinel.0.try_wait().expect("inspect sentinel").is_none());
}
