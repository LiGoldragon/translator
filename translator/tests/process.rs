//! The ends of a process call, each brought about.

use process_call_library::{
    Argument, Arguments, Ending, ExitCode, InputTaken, Milliseconds, ProcessCall, ProcessCallEnd,
    ProcessReturn, ProcessSignal, Program, RealTimeSignal, StandardError, StandardInput,
    StandardOutput, Stopped, Timeout, Unstarted,
};
use translator::Runnable;

/// A script handed to the shell, and what it reads.
struct Script(&'static str, StandardInput, i64);

trait Tried {
    fn tried(self) -> ProcessCallEnd;
}

impl Tried for Script {
    fn tried(self) -> ProcessCallEnd {
        let arguments = ["-c", self.0].map(|argument| Argument(argument.into()));
        ProcessCall {
            program: Program("sh".into()),
            arguments: Arguments(arguments.into()),
            standard_input: self.1,
            timeout: Timeout(Milliseconds(self.2)),
        }
        .run()
    }
}

trait Ends {
    fn whole(self, output: &str, error: &str) -> ProcessCallEnd;
}

impl Ends for Ending {
    fn whole(self, output: &str, error: &str) -> ProcessCallEnd {
        ProcessCallEnd::ProcessReturn(ProcessReturn {
            ending: self,
            input_taken: InputTaken::Whole,
            standard_output: StandardOutput(output.into()),
            standard_error: StandardError(error.into()),
        })
    }
}

const LONG: i64 = 20_000;

#[test]
fn exit_code_and_both_outputs() {
    let end = Script("echo out; echo err >&2; exit 3", StandardInput::Null, LONG).tried();
    assert_eq!(end, Ending::ExitCode(ExitCode(3)).whole("out\n", "err\n"));
}

#[test]
fn a_long_text_goes_in_and_comes_back() {
    let text = "a line of text\n".repeat(200_000);
    let end = Script("cat", StandardInput::Text(text.clone()), LONG).tried();
    assert_eq!(end, Ending::ExitCode(ExitCode(0)).whole(&text, ""));
}

#[test]
fn input_left_unread_is_partly_taken() {
    for text in ["short".to_owned(), "long".repeat(100_000)] {
        let end = Script("exec 0<&-; exit 0", StandardInput::Text(text), LONG).tried();
        let ProcessCallEnd::ProcessReturn(returned) = end else {
            panic!("{end:?}");
        };
        assert_eq!(returned.input_taken, InputTaken::Partly);
    }
}

#[test]
fn a_signal_has_its_name() {
    let end = Script("kill -USR1 $$", StandardInput::Null, LONG).tried();
    assert_eq!(
        end,
        Ending::ProcessSignal(ProcessSignal::UserFirst).whole("", "")
    );
    let end = Script("kill -40 $$", StandardInput::Null, LONG).tried();
    let signal = ProcessSignal::RealTimeSignal(RealTimeSignal(40));
    assert_eq!(end, Ending::ProcessSignal(signal).whole("", ""));
}

#[test]
fn what_it_leaves_running_is_not_waited_for() {
    let end = Script("echo out; sleep 60 & exit 0", StandardInput::Null, LONG).tried();
    assert_eq!(end, Ending::ExitCode(ExitCode(0)).whole("out\n", ""));
}

#[test]
fn stopped() {
    let end = Script("sleep 60", StandardInput::Null, 100).tried();
    assert_eq!(end, ProcessCallEnd::Stopped(Stopped::TimedOut));
    let end = Script("yes", StandardInput::Null, LONG).tried();
    assert_eq!(end, ProcessCallEnd::Stopped(Stopped::OutputTooLarge));
}

#[test]
fn unstarted() {
    for (program, expected) in [
        ("/nowhere", Unstarted::NotFound),
        ("/", Unstarted::NotPermitted),
    ] {
        let end = ProcessCall {
            program: Program(program.into()),
            arguments: Arguments(Vec::new()),
            standard_input: StandardInput::Null,
            timeout: Timeout(Milliseconds(LONG)),
        }
        .run();
        assert_eq!(end, ProcessCallEnd::Unstarted(expected));
    }
    let long = Argument("a".repeat(4_000_000));
    let end = ProcessCall {
        program: Program("true".into()),
        arguments: Arguments(vec![long]),
        standard_input: StandardInput::Null,
        timeout: Timeout(Milliseconds(LONG)),
    }
    .run();
    assert_eq!(end, ProcessCallEnd::Unstarted(Unstarted::ArgumentsTooLarge));
}
