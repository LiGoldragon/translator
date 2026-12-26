//! What this translator does with an emission: the part that is its own.

use std::sync::LazyLock;

use nexus::{Keeping, Kept, Unobserved};
use process_call_library::{
    Ending, ExitCode, InputTaken, ProcessCall, ProcessCallEnd, ProcessCallable, Program,
    StandardInput,
};
use translator::{Emittable, Tuned};

use crate::call::PasteCall;
use crate::emission::{Emission, Outcome, Paste};
use crate::paste::{FailedTool_Data, PasteCallEnd, PasteExit};
use crate::tuning::{Answering, Setting, Tuning};

/// What the translator keeps, in the signal file that is its one argument. It
/// is the program's own, so that `emit` is handed nothing.
pub static TUNING: LazyLock<Kept<Tuning>> = LazyLock::new(|| {
    let path = std::env::args_os().nth(1).expect("give the signal file");
    Kept::try_from(std::path::PathBuf::from(path)).expect("the signal file is read")
});

impl Answering for Kept<Tuning> {
    fn tune(&self, setting: &Setting) -> Result<Setting, crate::tuning::Output> {
        self.change(|tuning| match setting.clone() {
            Setting::PasteProgram(program) => tuning.paste_program_option = Some(program),
            Setting::Arguments(arguments) => tuning.arguments = arguments,
        });
        Ok(setting.clone())
    }
}

impl Emittable for Emission {
    type Outcome = Outcome;

    fn emit(&self) -> Result<Outcome, Unobserved> {
        match self {
            Self::Paste(paste) => paste.emit().map(Outcome::Pasting),
        }
    }
}

impl Emittable for Paste {
    type Outcome = PasteCallEnd;

    fn emit(&self) -> Result<PasteCallEnd, Unobserved> {
        Ok(PasteCall::from(self).run().unwrap_or(PasteCallEnd::Untuned))
    }
}

impl From<&Paste> for PasteCall {
    fn from(paste: &Paste) -> Self {
        Self {
            text: paste.text.clone(),
            timeout: paste.timeout,
        }
    }
}

impl Tuned for PasteCall {
    fn program(&self) -> Option<Program> {
        TUNING.read().paste_program_option.map(|program| program.0)
    }
}

impl ProcessCallable for PasteCall {
    type End = PasteCallEnd;

    fn call(&self, program: Program) -> ProcessCall {
        ProcessCall {
            program,
            arguments: TUNING.read().arguments,
            standard_input: StandardInput::Text(self.text.0.clone()),
            timeout: self.timeout,
        }
    }

    fn end(&self, end: ProcessCallEnd) -> PasteCallEnd {
        let returned = match end {
            ProcessCallEnd::Unstarted(unstarted) => return PasteCallEnd::Unstarted(unstarted),
            ProcessCallEnd::Stopped(stopped) => return PasteCallEnd::Stopped(stopped),
            ProcessCallEnd::ProcessReturn(returned) => returned,
        };
        let exit_code = match returned.ending {
            Ending::ProcessSignal(signal) => return PasteCallEnd::ProcessSignal(signal),
            Ending::ExitCode(exit_code) => exit_code,
        };
        PasteCallEnd::PasteExit(match (exit_code, returned.input_taken) {
            (ExitCode(0), InputTaken::Partly) => return PasteCallEnd::TextNotTakenWhole,
            (ExitCode(0), InputTaken::Whole) => PasteExit::Delivered,
            (ExitCode(2), _) => PasteExit::WrongArguments,
            (ExitCode(3), _) => PasteExit::NoFocusedWindow,
            (ExitCode(4), _) => PasteExit::FocusUnknown,
            (ExitCode(5), _) => PasteExit::FocusMoved,
            _ => PasteExit::FailedTool(FailedTool_Data {
                exit_code,
                standard_error: returned.standard_error,
            }),
        })
    }
}
