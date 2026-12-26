//! What maker's translator does with its one emission.

use crate::emission::{Emission, Generation_Data as Generation, Outcome};
use crate::maker::{CodeDirectory, DesignDirectory, Unmade};
use crate::translator::{DesignFile, GeneratorCall, GeneratorCallEnd, Programs};
use ::nexus::{Rejection, Unobserved};
use ::translator::{Calling, Worded};
use std::path::Path;
use std::{fs, io};
use translator_contract::{
    Emittable, Ending, ExitCode, PROGRAMS, ProcessCallEnd, ProcessCallable, ProcessReturn, Resting,
};

impl Emittable for Emission {
    type Outcome = Outcome;

    fn emit(&self) -> Result<Outcome, Unobserved> {
        let Emission::Generate(design) = self;
        let files = design.files().unwrap_or_default();
        if files.is_empty() {
            return Ok(Outcome::Generation(Generation::Unmade(
                Unmade::DesignNotFound,
            )));
        }
        let code = CodeDirectory(
            Path::new(&design.0)
                .with_file_name("code")
                .display()
                .to_string(),
        );
        let end = GeneratorCall {
            design_file_vector: files,
            code_directory: code.clone(),
        }
        .run();
        eprintln!("{}", end.word());
        match end {
            GeneratorCallEnd::Generated => Ok(Outcome::Generation(Generation::CodeDirectory(code))),
            GeneratorCallEnd::Rejected(_) => Ok(Outcome::Generation(Generation::Unmade(
                Unmade::DesignRefused,
            ))),
            GeneratorCallEnd::Untuned | GeneratorCallEnd::Unread(ProcessCallEnd::Unstarted(_)) => {
                Err(Unobserved::Rejection(Rejection::Unadmitted))
            }
            GeneratorCallEnd::Unread(_) => Err(Unobserved::Unanswered),
        }
    }
}

trait Designed {
    fn files(&self) -> io::Result<Vec<DesignFile>>;
}

impl Designed for DesignDirectory {
    fn files(&self) -> io::Result<Vec<DesignFile>> {
        let mut paths = fs::read_dir(&self.0)?
            .map(|entry| Ok(entry?.path()))
            .collect::<io::Result<Vec<_>>>()?;
        paths.retain(|path| {
            path.extension()
                .is_some_and(|extension| extension == "ethos")
        });
        paths.sort();
        Ok(paths
            .iter()
            .map(|path| DesignFile(path.display().to_string()))
            .collect())
    }
}

/// The generator is ethos-zero, asked by one datom.
impl ProcessCallable for GeneratorCall {
    type End = GeneratorCallEnd;

    fn run(&self) -> GeneratorCallEnd {
        let Some(generator) = PROGRAMS
            .read::<Programs>()
            .expect("the programs")
            .generator
            .0
        else {
            return GeneratorCallEnd::Untuned;
        };
        match generator.call(&[format!("Generate.{}", self.word())], "", None) {
            ProcessCallEnd::ProcessReturn(ProcessReturn {
                ending: Ending::ExitCode(ExitCode(0)),
                ..
            }) => GeneratorCallEnd::Generated,
            ProcessCallEnd::ProcessReturn(ProcessReturn {
                ending: Ending::ExitCode(ExitCode(1)),
                standard_output,
                ..
            }) if standard_output.0.starts_with("Rejected.") => {
                GeneratorCallEnd::Rejected(standard_output)
            }
            end => GeneratorCallEnd::Unread(end),
        }
    }
}
