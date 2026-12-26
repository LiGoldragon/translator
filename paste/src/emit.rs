//! What the translator does with a paste.

use crate::emission::{
    Emission, FailedTool_Data as FailedTool, Outcome, PasteCall, PasteCallEnd, PasteExit,
};
use crate::translator::{Paste, Programs};
use ::nexus::Unobserved;
use ::translator::Calling;
use translator_contract::{
    Emittable, Ending, ExitCode, InputTaken, PROGRAMS, ProcessCallEnd, ProcessCallable,
    ProcessReturn, Resting,
};

impl Emittable for Emission {
    type Outcome = Outcome;

    fn emit(&self) -> Result<Outcome, Unobserved> {
        let Emission::Paste(call) = self;
        Ok(Outcome::Pasting(call.run()))
    }
}

impl ProcessCallable for PasteCall {
    type End = PasteCallEnd;

    fn run(&self) -> PasteCallEnd {
        let Ok(Paste(Some(program))) = PROGRAMS.read().map(|held: Programs| held.paste) else {
            return PasteCallEnd::Untuned;
        };
        let ProcessReturn {
            ending,
            input_taken,
            standard_error,
            ..
        } = match program.call(&[], &self.text.0, Some(self.timeout)) {
            ProcessCallEnd::Unstarted(unstarted) => return PasteCallEnd::Unstarted(unstarted),
            ProcessCallEnd::Stopped(stopped) => return PasteCallEnd::Stopped(stopped),
            ProcessCallEnd::ProcessReturn(returned) => returned,
        };
        let code = match ending {
            Ending::ProcessSignal(signal) => return PasteCallEnd::ProcessSignal(signal),
            Ending::ExitCode(code) => code,
        };
        PasteCallEnd::PasteExit(match code.0 {
            0 if input_taken == InputTaken::Partly => return PasteCallEnd::TextNotTakenWhole,
            0 => PasteExit::Delivered,
            2 => PasteExit::WrongArguments,
            3 => PasteExit::NoFocusedWindow,
            4 => PasteExit::FocusUnknown,
            5 => PasteExit::FocusMoved,
            _ => PasteExit::FailedTool(FailedTool {
                exit_code: ExitCode(code.0),
                standard_error,
            }),
        })
    }
}
