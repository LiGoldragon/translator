//! What maker's translator does with its one emission.

use crate::emission::{Emission, Generation_Data as Generation, Outcome};
use crate::maker::{CodeDirectory, DesignDirectory, Unmade};
use crate::translator::{DesignFile, Generator, GeneratorCall, GeneratorCallEnd, Programs};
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
        let call = GeneratorCall {
            design_file_vector: files,
            code_directory: code.clone(),
        };
        match call.run() {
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
        let mut files = fs::read_dir(&self.0)?
            .map(|entry| Ok(DesignFile(entry?.path().display().to_string())))
            .collect::<io::Result<Vec<_>>>()?;
        files.retain(|file| file.0.ends_with(".ethos"));
        files.sort();
        Ok(files)
    }
}

/// The generator is ethos-zero, asked by one datom.
impl ProcessCallable for GeneratorCall {
    type End = GeneratorCallEnd;

    fn run(&self) -> GeneratorCallEnd {
        let Ok(Generator(Some(generator))) = PROGRAMS.read().map(|held: Programs| held.generator)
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
