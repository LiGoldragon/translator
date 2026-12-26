//! The generator: one argument, a design directory holding the Ethos of one
//! Nexus; it writes a Rust module for each file into the directory `code`
//! beside the design, and prints that directory.
//!
//! | it ends with | when |
//! |---|---|
//! | 0 | the code is written; the code directory is on standard output |
//! | 3 | the design directory is not there, or holds no Ethos |
//! | 4 | the design is refused; the file, the place and the error are on standard error |
//! | 5 | the code could not be written |

use ethos_zero::{
    Actualizing as _, Assembling as _, File, Locating as _, Module, Nexus, Potential,
    Verifying as _,
};
use std::{path::PathBuf, process::ExitCode};

struct Design(PathBuf);

enum Generation {
    Made(PathBuf),
    DesignNotFound,
    DesignRefused(String),
    Unwritten(String),
}

trait Generating {
    fn generate(&self) -> Generation;
}

trait Ending {
    fn end(self) -> ExitCode;
}

impl Generating for Design {
    fn generate(&self) -> Generation {
        let Ok(design) = std::fs::canonicalize(&self.0) else {
            return Generation::DesignNotFound;
        };
        let Ok(entries) = std::fs::read_dir(&design) else {
            return Generation::DesignNotFound;
        };
        let mut sources: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "ethos")
            })
            .collect();
        sources.sort();
        if sources.is_empty() {
            return Generation::DesignNotFound;
        }
        let mut modules = Vec::new();
        let mut texts = Vec::new();
        for source in &sources {
            let text = match std::fs::read_to_string(source) {
                Ok(text) => text,
                Err(error) => {
                    return Generation::DesignRefused(format!("{} {error}", source.display()));
                }
            };
            let potential = Potential::<File>::from(text);
            match potential.actualize() {
                Ok(file) => modules.push(Module {
                    stem: source
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    file,
                }),
                Err(error) => {
                    return Generation::DesignRefused(format!(
                        "{} {:?} {error:?}",
                        source.display(),
                        potential.locate(&error)
                    ));
                }
            }
            texts.push(potential);
        }
        let nexus = Nexus {
            modules,
            beside: Vec::new(),
        };
        let assembled = match nexus.verify().and_then(|()| nexus.assemble()) {
            Ok(assembled) => assembled,
            Err(refusal) => {
                return Generation::DesignRefused(format!(
                    "{} {:?} {:?}",
                    sources[refusal.module].display(),
                    texts[refusal.module].locate(&refusal.error),
                    refusal.error
                ));
            }
        };
        let code = design.with_file_name("code");
        if let Err(error) = std::fs::create_dir_all(&code) {
            return Generation::Unwritten(format!("{} {error}", code.display()));
        }
        for module in assembled {
            let target = code.join(format!("{}.rs", module.stem));
            if let Err(error) = std::fs::write(&target, module.rust) {
                return Generation::Unwritten(format!("{} {error}", target.display()));
            }
        }
        Generation::Made(code)
    }
}

impl Ending for Generation {
    fn end(self) -> ExitCode {
        match self {
            Self::Made(code) => {
                println!("{}", code.display());
                ExitCode::SUCCESS
            }
            Self::DesignNotFound => ExitCode::from(3),
            Self::DesignRefused(why) => {
                eprintln!("{why}");
                ExitCode::from(4)
            }
            Self::Unwritten(why) => {
                eprintln!("{why}");
                ExitCode::from(5)
            }
        }
    }
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    match (arguments.next(), arguments.next()) {
        (Some(design), None) => Design(PathBuf::from(design)).generate().end(),
        _ => {
            eprintln!("one argument: the design directory");
            ExitCode::from(2)
        }
    }
}
