//! The errors of a place: resolving its name and directories, and preparing
//! them for its Nexus to start. They are hand-written, apart from the
//! placement namespace generated from `placement.ethos`, which names
//! `PlacePreparationError` from here.

use std::io;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceResolutionError {
    EmptyName,
    UnsafeName(String),
    MissingEnvironment(&'static str),
    EmptyEnvironment(&'static str),
    NonUnicodeEnvironment(&'static str),
    RelativeEnvironment(&'static str),
}

impl std::fmt::Display for PlaceResolutionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "place resolution failed: {self:?}")
    }
}

impl std::error::Error for PlaceResolutionError {}

#[derive(Debug)]
pub enum PlacePreparationError {
    StateConflict { legacy: PathBuf, current: PathBuf },
    Io { path: PathBuf, source: io::Error },
}

impl std::fmt::Display for PlacePreparationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StateConflict { legacy, current } => write!(
                formatter,
                "legacy state {} and current state {} both exist",
                legacy.display(),
                current.display()
            ),
            Self::Io { path, source } => {
                write!(
                    formatter,
                    "place preparation at {} failed: {source}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for PlacePreparationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::StateConflict { .. } => None,
            Self::Io { source, .. } => Some(source),
        }
    }
}
