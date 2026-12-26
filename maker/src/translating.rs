//! The translator's own part: its one call, to the generator, what each end
//! of that call is named, and its tuning.

use crate::{
    NAME,
    calls::{FailedTool_Data, GeneratorCall, GeneratorCallEnd, GeneratorExit},
    emission::{Emission, Generate_Data, Generation_Data, Outcome},
    maker::{CodeDirectory, Unmade},
    tuning::{self, Setting, Tuning},
};
use translator::{
    Argument, Emittable, Executable, Kept, OutputLimit, Placing, ProcessCallEnd, ProcessCallable,
    Running, Text, TextBudget, Timeout, Tuned,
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

/// The generator is called with the design directory as its one argument.
impl ProcessCallable for GeneratorCall {
    type End = GeneratorCallEnd;
    type Tuning = Tuning;

    fn executable(&self, tuning: Tuning) -> Option<Executable> {
        tuning.generator_option.map(|generator| generator.0)
    }
    fn arguments(&self) -> Vec<Argument> {
        vec![Argument(self.design_directory.0.clone())]
    }
    fn input(&self) -> Option<Text> {
        None
    }
    fn timeout(&self) -> Timeout {
        self.timeout
    }
    fn end(&self, end: ProcessCallEnd) -> GeneratorCallEnd {
        match end {
            ProcessCallEnd::Untuned => GeneratorCallEnd::Untuned,
            ProcessCallEnd::Unstarted(unstarted) => GeneratorCallEnd::Unstarted(unstarted),
            ProcessCallEnd::Stopped(stopped) => GeneratorCallEnd::Stopped(stopped),
            ProcessCallEnd::ProcessSignal(signal) => GeneratorCallEnd::ProcessSignal(signal),
            ProcessCallEnd::Returned(returned) => {
                GeneratorCallEnd::GeneratorExit(match returned.exit_code.0 {
                    0 => GeneratorExit::Made(CodeDirectory(
                        returned.standard_output.0.trim_end().to_owned(),
                    )),
                    3 => GeneratorExit::DesignNotFound,
                    4 => GeneratorExit::DesignRefused(returned.standard_error),
                    _ => GeneratorExit::FailedTool(FailedTool_Data {
                        exit_code: returned.exit_code,
                        standard_error: returned.standard_error,
                    }),
                })
            }
        }
    }
}

impl From<&Generate_Data> for GeneratorCall {
    fn from(generate: &Generate_Data) -> Self {
        Self {
            design_directory: generate.design_directory.clone(),
            timeout: generate.timeout,
        }
    }
}

/// What the Nexus is told of the call's end: every end by its name, and no
/// number of the generator's.
impl From<GeneratorCallEnd> for Generation_Data {
    fn from(end: GeneratorCallEnd) -> Self {
        match end {
            GeneratorCallEnd::GeneratorExit(GeneratorExit::Made(code)) => Self::CodeDirectory(code),
            GeneratorCallEnd::GeneratorExit(GeneratorExit::DesignNotFound) => {
                Self::Unmade(Unmade::DesignNotFound)
            }
            GeneratorCallEnd::GeneratorExit(GeneratorExit::DesignRefused(_)) => {
                Self::Unmade(Unmade::DesignRefused)
            }
            GeneratorCallEnd::GeneratorExit(GeneratorExit::FailedTool(_)) => {
                Self::Unmade(Unmade::FailedTool)
            }
            GeneratorCallEnd::Untuned => Self::Unmade(Unmade::Untuned),
            GeneratorCallEnd::Unstarted(unstarted) => Self::Unmade(Unmade::Unstarted(unstarted)),
            GeneratorCallEnd::Stopped(stopped) => Self::Unmade(Unmade::Stopped(stopped)),
            GeneratorCallEnd::ProcessSignal(signal) => Self::Unmade(Unmade::ProcessSignal(signal)),
        }
    }
}

impl Emittable for Generate_Data {
    type Outcome = Generation_Data;
    fn emit(&self) -> Generation_Data {
        GeneratorCall::from(self).run().into()
    }
}

impl Emittable for Emission {
    type Outcome = Outcome;
    fn emit(&self) -> Outcome {
        match self {
            Self::Generate(generate) => Outcome::Generation(generate.emit()),
        }
    }
}

/// The tuning socket is answered by the translator's Matrix as it stands.
impl tuning::Answering for Tuning {
    fn tune(&self, setting: &Setting) -> Result<Setting, tuning::Output> {
        let mut tuning = self.clone();
        match setting.clone() {
            Setting::Generator(generator) => tuning.generator_option = Some(generator),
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
    fn r#try(&self, call: &GeneratorCall) -> Result<GeneratorCallEnd, tuning::Output> {
        Ok(call.run())
    }
}
