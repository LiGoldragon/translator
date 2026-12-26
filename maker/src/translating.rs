//! What this translator does with an emission: the part that is its own.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::LazyLock;

use nexus::{Keeping, Kept, Rejection, Unobserved};
use process_call_library::{
    Argument, Arguments, Ending, ExitCode, ProcessCall, ProcessCallEnd, ProcessCallable, Program,
    StandardInput,
};
use translator::{Emittable, Returned, Tuned, Writing};

use crate::emission::{Emission, Generate, Generation_Data, Outcome};
use crate::generator::{DesignFile, Generate_Data, GeneratorCall, GeneratorRequest};
use crate::signal::{CodeDirectory, Unmade};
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
            Setting::Generator(generator) => tuning.generator_option = Some(generator),
            Setting::CodeDirectoryName(name) => tuning.code_directory_name = name,
            Setting::Timeout(timeout) => tuning.timeout = timeout,
        });
        Ok(setting.clone())
    }
}

impl Emittable for Emission {
    type Outcome = Outcome;

    fn emit(&self) -> Result<Outcome, Unobserved> {
        match self {
            Self::Generate(generate) => generate.emit().map(Outcome::Generation),
        }
    }
}

impl Emittable for Generate {
    type Outcome = Generation_Data;

    fn emit(&self) -> Result<Generation_Data, Unobserved> {
        match GeneratorCall::try_from(self) {
            Ok(call) => call
                .run()
                .unwrap_or(Err(Unobserved::Rejection(Rejection::Untuned))),
            Err(unmade) => Ok(Generation_Data::Unmade(unmade)),
        }
    }
}

/// The design is every ethos file of its directory.
impl TryFrom<&Generate> for GeneratorCall {
    type Error = Unmade;

    fn try_from(generate: &Generate) -> Result<Self, Unmade> {
        let tuning = TUNING.read();
        let design = Path::new(&generate.0.0);
        let mut files = Vec::new();
        for entry in design.read_dir().map_err(Unmade::from)? {
            let path = entry.map_err(Unmade::from)?.path();
            if path.extension().is_some_and(|kind| kind == "ethos") {
                files.push(DesignFile(path.to_string_lossy().into_owned()));
            }
        }
        files.sort();
        let code = design.with_file_name(tuning.code_directory_name.0);
        Ok(Self {
            design_file_vector: files,
            code_directory: CodeDirectory(code.to_string_lossy().into_owned()),
            timeout: tuning.timeout,
        })
    }
}

impl From<std::io::Error> for Unmade {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory => Self::DesignNotFound,
            _ => Self::DesignUnreadable,
        }
    }
}

impl Tuned for GeneratorCall {
    fn program(&self) -> Option<Program> {
        TUNING.read().generator_option.map(|generator| generator.0)
    }
}

impl ProcessCallable for GeneratorCall {
    type End = Result<Generation_Data, Unobserved>;

    fn call(&self, program: Program) -> ProcessCall {
        let request = GeneratorRequest::Generate(Generate_Data {
            design_file_vector: self.design_file_vector.clone(),
            code_directory: self.code_directory.clone(),
        });
        ProcessCall {
            program,
            arguments: Arguments(vec![Argument(request.datom())]),
            standard_input: StandardInput::Null,
            timeout: self.timeout,
        }
    }

    fn end(&self, end: ProcessCallEnd) -> Result<Generation_Data, Unobserved> {
        let returned = end.returned()?;
        Ok(match &returned.ending {
            Ending::ExitCode(ExitCode(0)) => {
                Generation_Data::CodeDirectory(self.code_directory.clone())
            }
            Ending::ExitCode(ExitCode(1))
                if returned.standard_output.0.starts_with("Rejected.") =>
            {
                Generation_Data::Unmade(Unmade::DesignRefused(returned.standard_output))
            }
            _ => Generation_Data::Unmade(Unmade::GeneratorFailed(returned)),
        })
    }
}
