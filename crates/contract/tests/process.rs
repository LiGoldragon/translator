use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use nexus::{Rejection, Unobserved};
use translator_contract::{
    Argument, Arguments, Emittable, Ending, ExitCode, Milliseconds, ProcessCall, ProcessCallEnd,
    ProcessReturn, Program, SignalNumber, StandardInput, Stopped, Timeout, Unstarted,
};

/// Signal's own maximum, the bytes of a return that are read.
const MAXIMUM: usize = signal::MAXIMUM_SIGNAL_BYTES;

fn timeout(timeout: Duration) -> Timeout {
    Timeout(Milliseconds(
        i64::try_from(timeout.as_millis()).expect("test timeout"),
    ))
}

fn shell(script: &str, timeout: Timeout) -> ProcessCallEnd {
    fed(script, StandardInput::Null, timeout)
}

/// The script run by the shell, reading `standard_input`.
fn fed(script: &str, standard_input: StandardInput, timeout: Timeout) -> ProcessCallEnd {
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

fn returned(end: ProcessCallEnd) -> ProcessReturn {
    match end {
        ProcessCallEnd::ProcessReturn(returned) => returned,
        other => panic!("the program returned nothing: {other:?}"),
    }
}

#[test]
fn captures_both_streams_within_one_joint_limit() {
    let returned = returned(shell(
        "printf out; printf err >&2",
        timeout(Duration::from_secs(2)),
    ));
    assert_eq!(returned.ending, Ending::Exited(ExitCode(0)));
    assert_eq!(returned.standard_output.0, "out");
    assert_eq!(returned.standard_error.0, "err");
}

#[test]
fn rapid_child_exit_still_drains_stderr() {
    for _ in 0..64 {
        let returned = returned(shell(
            "printf refusal >&2; exit 7",
            timeout(Duration::from_secs(2)),
        ));
        assert_eq!(returned.ending, Ending::Exited(ExitCode(7)));
        assert_eq!(returned.standard_error.0, "refusal");
    }
}

#[test]
fn output_larger_than_one_read_is_kept_whole() {
    let returned = returned(shell(
        "head -c 300000 /dev/zero",
        timeout(Duration::from_secs(5)),
    ));
    assert_eq!(returned.ending, Ending::Exited(ExitCode(0)));
    assert_eq!(returned.standard_output.0.len(), 300_000);
}

#[test]
fn a_program_that_closes_its_pipes_and_runs_on_is_waited_out() {
    let started = Instant::now();
    let returned = returned(shell(
        "exec >&- 2>&-; sleep 0.2; exit 3",
        timeout(Duration::from_secs(5)),
    ));
    assert_eq!(returned.ending, Ending::Exited(ExitCode(3)));
    assert!(started.elapsed() >= Duration::from_millis(200));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn what_a_program_leaves_running_neither_holds_the_call_nor_ends_with_it() {
    let started = Instant::now();
    let ended = returned(shell(
        "sleep 30 & printf $!; printf refusal >&2; exit 3",
        timeout(Duration::from_secs(20)),
    ));
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(ended.ending, Ending::Exited(ExitCode(3)));
    assert_eq!(ended.standard_error.0, "refusal");
    // The shell's kill succeeds on a process that still runs, and on no other.
    let killed = returned(shell(
        &format!("kill {}", ended.standard_output.0),
        timeout(Duration::from_secs(2)),
    ));
    assert_eq!(killed.ending, Ending::Exited(ExitCode(0)));
}

#[test]
fn a_return_of_exactly_the_maximum_is_returned_whole() {
    let returned = returned(shell(
        &format!("head -c {MAXIMUM} /dev/zero"),
        timeout(Duration::from_secs(20)),
    ));
    assert_eq!(returned.ending, Ending::Exited(ExitCode(0)));
    assert_eq!(returned.standard_output.0.len(), MAXIMUM);
}

#[test]
fn both_streams_together_are_held_to_the_maximum() {
    let half = MAXIMUM / 2;
    let returned = returned(shell(
        &format!("head -c {half} /dev/zero; head -c {half} /dev/zero >&2"),
        timeout(Duration::from_secs(20)),
    ));
    assert_eq!(
        returned.standard_output.0.len() + returned.standard_error.0.len(),
        half * 2
    );
}

#[test]
fn a_return_just_over_the_maximum_kills_and_reaps_group() {
    let started = Instant::now();
    let outcome = shell(
        &format!("head -c {} /dev/zero; sleep 30", MAXIMUM + 1),
        timeout(Duration::from_secs(20)),
    );
    assert_eq!(outcome, ProcessCallEnd::Stopped(Stopped::OutputTooLarge));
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
    assert_eq!(outcome, ProcessCallEnd::Stopped(Stopped::OutputTooLarge));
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
    assert_eq!(outcome, ProcessCallEnd::Stopped(Stopped::TimedOut));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_program_that_does_not_start_says_why() {
    let called = |program: &str| {
        ProcessCall {
            program: Program(program.into()),
            arguments: Arguments(Vec::new()),
            standard_input: StandardInput::Null,
            timeout: timeout(Duration::from_secs(1)),
        }
        .called()
    };
    let directory = std::env::temp_dir().join(format!("process-call-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("test directory");
    let file = |name: &str, mode: u32| {
        let path = directory.join(name);
        std::fs::write(&path, "\0 no program").expect("test file");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("test mode");
        path.to_str().expect("test path").to_owned()
    };
    assert_eq!(
        called("/definitely/not/a/program"),
        ProcessCallEnd::Unstarted(Unstarted::NotFound)
    );
    assert_eq!(
        called(&file("unpermitted", 0o644)),
        ProcessCallEnd::Unstarted(Unstarted::NotPermitted)
    );
    assert_eq!(
        called(&file("unrunnable", 0o755)),
        ProcessCallEnd::Unstarted(Unstarted::NotRunnable)
    );
    assert!(matches!(
        called(&"long/".repeat(4096)),
        ProcessCallEnd::Unstarted(Unstarted::SystemRefused(_))
    ));
    std::fs::remove_dir_all(&directory).expect("test directory removed");
}

#[test]
fn a_program_ended_by_a_signal_names_it() {
    let returned = returned(shell("kill -9 $$", timeout(Duration::from_secs(2))));
    assert_eq!(returned.ending, Ending::Signaled(SignalNumber(9)));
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
    assert_eq!(returned.ending, Ending::Exited(ExitCode(3)));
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
fn no_time_at_all_is_past_at_once() {
    for milliseconds in [0, -1] {
        assert_eq!(
            shell("sleep 30", Timeout(Milliseconds(milliseconds))),
            ProcessCallEnd::Stopped(Stopped::TimedOut)
        );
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

    assert_eq!(outcome, ProcessCallEnd::Stopped(Stopped::TimedOut));
    assert!(sentinel.0.try_wait().expect("inspect sentinel").is_none());
}

#[test]
fn a_program_reads_the_text_on_its_standard_input() {
    let returned = returned(fed(
        "cat",
        StandardInput::Text("one request".into()),
        timeout(Duration::from_secs(2)),
    ));
    assert_eq!(returned.ending, Ending::Exited(ExitCode(0)));
    assert_eq!(returned.standard_output.0, "one request");
}

#[test]
fn a_program_given_no_input_reads_its_end_at_once() {
    for standard_input in [StandardInput::Null, StandardInput::Text(String::new())] {
        let returned = returned(fed("cat", standard_input, timeout(Duration::from_secs(2))));
        assert_eq!(returned.ending, Ending::Exited(ExitCode(0)));
        assert!(returned.standard_output.0.is_empty());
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
    assert_eq!(returned.ending, Ending::Exited(ExitCode(0)));
    assert_eq!(returned.standard_output.0.len(), text.len());
    assert!(returned.standard_output.0 == text);
}

#[test]
fn a_program_that_ends_without_reading_its_input_has_failed_nothing() {
    for _ in 0..16 {
        let returned = returned(fed(
            "exit 4",
            StandardInput::Text(long_text()),
            timeout(Duration::from_secs(2)),
        ));
        assert_eq!(returned.ending, Ending::Exited(ExitCode(4)));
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
    assert_eq!(returned.ending, Ending::Exited(ExitCode(0)));
    assert_eq!(returned.standard_output.0, "done");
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
    assert_eq!(returned.ending, Ending::Exited(ExitCode(0)));
    assert_eq!(returned.standard_output.0, "request");
}

#[test]
fn the_deadline_ends_a_program_that_leaves_its_input_unread() {
    let started = Instant::now();
    let outcome = fed(
        "sleep 30",
        StandardInput::Text(long_text()),
        timeout(Duration::from_millis(50)),
    );
    assert_eq!(outcome, ProcessCallEnd::Stopped(Stopped::TimedOut));
    assert!(started.elapsed() < Duration::from_secs(2));
}
