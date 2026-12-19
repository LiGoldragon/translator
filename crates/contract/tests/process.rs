use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use nexus::{Rejection, Unobserved};
use translator_contract::{
    Argument, Arguments, Emittable, ProcessCall, ProcessOutcome, Program, Returned, StandardInput,
    Timeout, Unfinished, Unstarted,
};

/// Signal's own maximum, the bytes of a return that are read.
const MAXIMUM: usize = signal::MAXIMUM_SIGNAL_BYTES;

fn timeout(timeout: Duration) -> Timeout {
    Timeout(i64::try_from(timeout.as_millis()).expect("test timeout"))
}

fn shell(script: &str, timeout: Timeout) -> ProcessOutcome {
    fed(script, StandardInput::Null, timeout)
}

/// The script run by the shell, reading `standard_input`.
fn fed(script: &str, standard_input: StandardInput, timeout: Timeout) -> ProcessOutcome {
    ProcessCall {
        program: Program("/bin/sh".into()),
        arguments: Arguments(vec![Argument("-c".into()), Argument(script.into())]),
        standard_input,
        timeout,
    }
    .called()
}

/// A text several times what a pipe holds.
fn long_text() -> String {
    "request ".repeat(40_000)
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
        timeout(Duration::from_secs(2)),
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
            timeout(Duration::from_secs(2)),
        ));
        assert_eq!(returned.status.code(), Some(7));
        assert_eq!(returned.stderr, b"refusal");
    }
}

#[test]
fn output_larger_than_one_read_is_kept_whole() {
    let returned = returned(shell(
        "head -c 300000 /dev/zero",
        timeout(Duration::from_secs(5)),
    ));
    assert!(returned.status.success());
    assert_eq!(returned.stdout.len(), 300_000);
}

#[test]
fn a_program_that_closes_its_pipes_and_runs_on_is_waited_out() {
    let started = Instant::now();
    let returned = returned(shell(
        "exec >&- 2>&-; sleep 0.2; exit 3",
        timeout(Duration::from_secs(5)),
    ));
    assert_eq!(returned.status.code(), Some(3));
    assert!(started.elapsed() >= Duration::from_millis(200));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_return_of_exactly_the_maximum_is_returned_whole() {
    let returned = returned(shell(
        &format!("head -c {MAXIMUM} /dev/zero"),
        timeout(Duration::from_secs(20)),
    ));
    assert!(returned.status.success());
    assert_eq!(returned.stdout.len(), MAXIMUM);
}

#[test]
fn both_streams_together_are_held_to_the_maximum() {
    let half = MAXIMUM / 2;
    let returned = returned(shell(
        &format!("head -c {half} /dev/zero; head -c {half} /dev/zero >&2"),
        timeout(Duration::from_secs(20)),
    ));
    assert_eq!(returned.stdout.len() + returned.stderr.len(), half * 2);
}

#[test]
fn a_return_just_over_the_maximum_kills_and_reaps_group() {
    let started = Instant::now();
    let outcome = shell(
        &format!("head -c {} /dev/zero; sleep 30", MAXIMUM + 1),
        timeout(Duration::from_secs(20)),
    );
    assert!(matches!(
        outcome,
        ProcessOutcome::Unfinished(Unfinished::OutputLimit)
    ));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn both_streams_together_over_the_maximum_end_the_call() {
    let half = MAXIMUM / 2;
    let outcome = shell(
        &format!(
            "head -c {half} /dev/zero; head -c {} /dev/zero >&2; sleep 30",
            half + 1
        ),
        timeout(Duration::from_secs(20)),
    );
    assert!(matches!(
        outcome,
        ProcessOutcome::Unfinished(Unfinished::OutputLimit)
    ));
}

#[test]
fn an_emitted_return_over_the_maximum_is_unanswered() {
    let call = ProcessCall {
        program: Program("/bin/sh".into()),
        arguments: Arguments(vec![
            Argument("-c".into()),
            Argument(format!("head -c {} /dev/zero", MAXIMUM + 1)),
        ]),
        standard_input: StandardInput::Null,
        timeout: timeout(Duration::from_secs(20)),
    };
    assert_eq!(call.emit().err(), Some(Unobserved::Unanswered));
}

#[test]
fn deadline_kills_group_with_background_child_holding_pipes() {
    let started = Instant::now();
    let outcome = shell("sleep 30 & wait", timeout(Duration::from_millis(50)));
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
        standard_input: StandardInput::Null,
        timeout: timeout(Duration::from_secs(1)),
    }
    .called();
    assert!(matches!(
        outcome,
        ProcessOutcome::Unstarted(Unstarted::Spawn(_))
    ));
}

#[test]
fn an_emitted_call_is_its_return_or_how_it_went_unobserved() {
    let call = |program: &str, script: &str, duration: Duration| ProcessCall {
        program: Program(program.into()),
        arguments: Arguments(vec![Argument("-c".into()), Argument(script.into())]),
        standard_input: StandardInput::Null,
        timeout: timeout(duration),
    };
    let returned = call("/bin/sh", "exit 3", Duration::from_secs(5))
        .emit()
        .expect("a program that ran and ended is its return");
    assert_eq!(returned.status.code(), Some(3));
    assert_eq!(
        call("/definitely/not/a/program", "", Duration::from_secs(1))
            .emit()
            .err(),
        Some(Unobserved::Rejected(Rejection::Unadmitted))
    );
    assert_eq!(
        call("/bin/sh", "sleep 5", Duration::from_millis(100))
            .emit()
            .err(),
        Some(Unobserved::Unanswered)
    );
}

#[test]
fn a_timeout_that_names_no_end_calls_nothing() {
    for timeout in [Timeout(0), Timeout(-1)] {
        let outcome = shell("exit 0", timeout);
        assert!(matches!(
            outcome,
            ProcessOutcome::Unstarted(Unstarted::Timeout)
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
    let outcome = shell("sleep 30 & wait", timeout(Duration::from_millis(50)));

    assert!(matches!(
        outcome,
        ProcessOutcome::Unfinished(Unfinished::Deadline)
    ));
    assert!(sentinel.0.try_wait().expect("inspect sentinel").is_none());
}

#[test]
fn a_program_reads_the_text_on_its_standard_input() {
    let returned = returned(fed(
        "cat",
        StandardInput::Text("one request".into()),
        timeout(Duration::from_secs(2)),
    ));
    assert!(returned.status.success());
    assert_eq!(returned.stdout, b"one request");
}

#[test]
fn a_program_given_no_input_reads_its_end_at_once() {
    for standard_input in [StandardInput::Null, StandardInput::Text(String::new())] {
        let returned = returned(fed("cat", standard_input, timeout(Duration::from_secs(2))));
        assert!(returned.status.success());
        assert!(returned.stdout.is_empty());
    }
}

#[test]
fn a_text_larger_than_a_pipe_is_written_whole_while_its_output_is_read() {
    let text = long_text();
    let returned = returned(fed(
        "cat",
        StandardInput::Text(text.clone()),
        timeout(Duration::from_secs(5)),
    ));
    assert!(returned.status.success());
    assert_eq!(returned.stdout.len(), text.len());
    assert!(returned.stdout == text.as_bytes());
}

#[test]
fn a_program_that_ends_without_reading_its_input_has_failed_nothing() {
    for _ in 0..16 {
        let returned = returned(fed(
            "exit 4",
            StandardInput::Text(long_text()),
            timeout(Duration::from_secs(2)),
        ));
        assert_eq!(returned.status.code(), Some(4));
    }
}

#[test]
fn a_program_that_closes_its_input_and_runs_on_is_waited_out() {
    let started = Instant::now();
    let returned = returned(fed(
        "exec <&-; sleep 0.2; printf done",
        StandardInput::Text(long_text()),
        timeout(Duration::from_secs(5)),
    ));
    assert!(returned.status.success());
    assert_eq!(returned.stdout, b"done");
    assert!(started.elapsed() >= Duration::from_millis(200));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_program_that_reads_part_of_its_input_keeps_what_it_wrote() {
    let returned = returned(fed(
        "head -c 7",
        StandardInput::Text(long_text()),
        timeout(Duration::from_secs(2)),
    ));
    assert!(returned.status.success());
    assert_eq!(returned.stdout, b"request");
}

#[test]
fn the_deadline_ends_a_program_that_leaves_its_input_unread() {
    let started = Instant::now();
    let outcome = fed(
        "sleep 30",
        StandardInput::Text(long_text()),
        timeout(Duration::from_millis(50)),
    );
    assert!(matches!(
        outcome,
        ProcessOutcome::Unfinished(Unfinished::Deadline)
    ));
    assert!(started.elapsed() < Duration::from_secs(2));
}
