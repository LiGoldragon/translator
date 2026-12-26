//! The translator's own part: the call to the paste program, what each end
//! of that call is named, and its tuning.

use crate::{
    NAME,
    calls::{FailedTool_Data, PasteCall, PasteCallEnd, PasteExit},
    emission::{Emission, Outcome, Paste_Data, Pasting_Data, Unpasted},
    tuning::{self, Setting, Tuning},
};
use translator::{
    Argument, Emittable, Executable, InputTaken, Kept, OutputLimit, Placing, ProcessCallEnd,
    ProcessCallable, Running, Text, TextBudget, Timeout, Tuned,
};

impl Kept for Tuning {
    fn file() -> std::path::PathBuf {
        NAME.translator_matrix()
    }
}

impl Tuned for Tuning {
    fn output_limit(&self) -> OutputLimit {
        self.output_limit
    }
    fn text_budget(&self) -> TextBudget {
        self.text_budget.clone()
    }
}

/// The paste program is called with no argument, and the text on its
/// standard input.
impl ProcessCallable for PasteCall {
    type End = PasteCallEnd;
    type Tuning = Tuning;

    fn executable(&self, tuning: Tuning) -> Option<Executable> {
        tuning.paste_program_option.map(|program| program.0)
    }
    fn arguments(&self) -> Vec<Argument> {
        Vec::new()
    }
    fn input(&self) -> Option<Text> {
        Some(self.text.clone())
    }
    fn timeout(&self) -> Timeout {
        self.timeout
    }
    fn end(&self, end: ProcessCallEnd) -> PasteCallEnd {
        match end {
            ProcessCallEnd::Untuned => PasteCallEnd::Untuned,
            ProcessCallEnd::Unstarted(unstarted) => PasteCallEnd::Unstarted(unstarted),
            ProcessCallEnd::Stopped(stopped) => PasteCallEnd::Stopped(stopped),
            ProcessCallEnd::ProcessSignal(signal) => PasteCallEnd::ProcessSignal(signal),
            ProcessCallEnd::Returned(returned) => {
                match (returned.exit_code.0, returned.input_taken) {
                    (0, InputTaken::Partly) => PasteCallEnd::TextNotTakenWhole,
                    (0, InputTaken::Whole) => PasteCallEnd::PasteExit(PasteExit::Delivered),
                    (2, _) => PasteCallEnd::PasteExit(PasteExit::WrongArguments),
                    (3, _) => PasteCallEnd::PasteExit(PasteExit::NoFocusedWindow),
                    (4, _) => PasteCallEnd::PasteExit(PasteExit::FocusUnknown),
                    (5, _) => PasteCallEnd::PasteExit(PasteExit::FocusMoved),
                    _ => PasteCallEnd::PasteExit(PasteExit::FailedTool(FailedTool_Data {
                        exit_code: returned.exit_code,
                        standard_error: returned.standard_error,
                    })),
                }
            }
        }
    }
}

impl From<&Paste_Data> for PasteCall {
    fn from(paste: &Paste_Data) -> Self {
        Self {
            text: paste.text.clone(),
            timeout: paste.timeout,
        }
    }
}

/// What the Nexus is told of the call's end: every end by its name, and no
/// number of the paste program's.
impl From<PasteCallEnd> for Pasting_Data {
    fn from(end: PasteCallEnd) -> Self {
        match end {
            PasteCallEnd::PasteExit(PasteExit::Delivered) => Self::Pasted,
            PasteCallEnd::PasteExit(PasteExit::WrongArguments) => {
                Self::Unpasted(Unpasted::WrongArguments)
            }
            PasteCallEnd::PasteExit(PasteExit::NoFocusedWindow) => {
                Self::Unpasted(Unpasted::NoFocusedWindow)
            }
            PasteCallEnd::PasteExit(PasteExit::FocusUnknown) => {
                Self::Unpasted(Unpasted::FocusUnknown)
            }
            PasteCallEnd::PasteExit(PasteExit::FocusMoved) => Self::Unpasted(Unpasted::FocusMoved),
            PasteCallEnd::PasteExit(PasteExit::FailedTool(_)) => {
                Self::Unpasted(Unpasted::FailedTool)
            }
            PasteCallEnd::TextNotTakenWhole => Self::Unpasted(Unpasted::TextNotTakenWhole),
            PasteCallEnd::Untuned => Self::Unpasted(Unpasted::Untuned),
            PasteCallEnd::Unstarted(unstarted) => Self::Unpasted(Unpasted::Unstarted(unstarted)),
            PasteCallEnd::Stopped(stopped) => Self::Unpasted(Unpasted::Stopped(stopped)),
            PasteCallEnd::ProcessSignal(signal) => Self::Unpasted(Unpasted::ProcessSignal(signal)),
        }
    }
}

impl Emittable for Paste_Data {
    type Outcome = Pasting_Data;
    fn emit(&self) -> Pasting_Data {
        PasteCall::from(self).run().into()
    }
}

impl Emittable for Emission {
    type Outcome = Outcome;
    fn emit(&self) -> Outcome {
        match self {
            Self::Paste(paste) => Outcome::Pasting(paste.emit()),
        }
    }
}

/// The tuning socket is answered by the translator's Matrix as it stands.
impl tuning::Answering for Tuning {
    fn tune(&self, setting: &Setting) -> Result<Setting, tuning::Output> {
        let mut tuning = self.clone();
        match setting.clone() {
            Setting::PasteProgram(program) => tuning.paste_program_option = Some(program),
            Setting::OutputLimit(limit) => tuning.output_limit = limit,
            Setting::TextBudget(budget) => tuning.text_budget = budget,
        }
        match tuning.keep() {
            Ok(()) => Ok(setting.clone()),
            Err(_) => Err(tuning::Output::Unkept),
        }
    }
    fn read(&self) -> Result<Tuning, tuning::Output> {
        Ok(self.clone())
    }
    fn r#try(&self, call: &PasteCall) -> Result<PasteCallEnd, tuning::Output> {
        Ok(call.run())
    }
}
