//! A CLI's whole invocation: one datom, and the place its configuration
//! names.

use std::process::ExitCode;

use datom_codec::Datomizable;
use nexus_exchange::Named;
use protos::{Protosizable, Textualizable};
use shared_translator::placement::PlaceResolutionError;

use crate::client::{ClientError, TextClient, TextRequesting, TranslatorPlacing};
use crate::configuration::{ConfigurationFile, ConfigurationLocating};
pub use crate::generated::AnswerPrinting;
use crate::generated::ConfigurationReading;
use crate::generated::{ClientFailure, ConfigurationRefusal, Printed, Reason, TextLane};

/// The text lane a CLI speaks on, and the one datom it sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextInvocation {
    pub client: TextClient,
    pub text: String,
}

/// Why a CLI sends nothing.
#[derive(Debug)]
pub enum InvocationRefusal {
    /// The arguments are not one datom.
    Usage,
    /// The configuration cannot be found, read or understood.
    Configuration(ConfigurationRefusal),
    /// The place the configuration names does not resolve.
    Place(PlaceResolutionError),
}

pub trait Invoking: Sized {
    /// Reads `'<datom>'`, the CLI's whole argument list, and places the lane
    /// `lane` of the translator of the Nexus `Component` in the place
    /// `configuration` names, resolved under the runtime root. Each frame is
    /// bounded by Signal's largest.
    fn from_arguments<Component: Named>(
        lane: TextLane,
        arguments: impl Iterator<Item = String>,
        configuration: &ConfigurationFile,
    ) -> Result<Self, InvocationRefusal>;
}

impl Invoking for TextInvocation {
    fn from_arguments<Component: Named>(
        lane: TextLane,
        mut arguments: impl Iterator<Item = String>,
        configuration: &ConfigurationFile,
    ) -> Result<Self, InvocationRefusal> {
        let (Some(text), None) = (arguments.next(), arguments.next()) else {
            return Err(InvocationRefusal::Usage);
        };
        let configured = configuration
            .read()
            .map_err(InvocationRefusal::Configuration)?;
        let client = TextClient::placed::<Component>(
            &configured.place_name.0,
            lane,
            signal::MAXIMUM_SIGNAL_BYTES,
        )
        .map_err(InvocationRefusal::Place)?;
        Ok(Self { client, text })
    }
}

/// The datom is sent and each answer printed on a line of its own, until the
/// translator ends them.
impl AnswerPrinting for TextInvocation {
    fn print_answers(&self) -> Result<Printed, ClientError> {
        self.client
            .request_stream(&self.text, |answer| {
                println!("{answer}");
                true
            })
            .map(|()| Printed {})
    }
}

/// A CLI run whole: its arguments, its configuration, its answers.
pub trait TextCommand {
    /// Runs the CLI of the Nexus `Component` on `lane`: each answer printed,
    /// then success; a failure the translator answered, or no answer, printed
    /// on standard error as its datom, exit 1; a refusal before anything is
    /// sent printed there so too, or how the CLI is used, exit 2.
    fn run<Component: Named>(lane: TextLane, arguments: impl Iterator<Item = String>) -> ExitCode;
}

impl TextCommand for TextInvocation {
    fn run<Component: Named>(lane: TextLane, arguments: impl Iterator<Item = String>) -> ExitCode {
        let invocation = ConfigurationFile::of_process::<Component>()
            .map_err(InvocationRefusal::Configuration)
            .and_then(|configuration| {
                Self::from_arguments::<Component>(lane, arguments, &configuration)
            });
        match invocation {
            Ok(invocation) => match invocation.print_answers() {
                Ok(Printed {}) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            },
            Err(refusal) => {
                eprintln!("{}", refusal.text::<Component>());
                ExitCode::from(InvocationRefusal::EXIT)
            }
        }
    }
}

/// A value as the CLI prints it: its datom.
pub(crate) trait Written {
    fn written(&self) -> String;
}

impl<Value: Datomizable> Written for Value {
    fn written(&self) -> String {
        self.datomize(Vec::new()).protosize().textualize()
    }
}

/// A refusal as the CLI reports it.
pub trait RefusalReporting {
    /// The status a CLI that sent nothing exits with.
    const EXIT: u8 = 2;

    /// What the CLI prints: a refusal as its datom, that of a configuration
    /// naming the file, or how the CLI is used.
    fn text<Component: Named>(&self) -> String;
}

impl RefusalReporting for InvocationRefusal {
    fn text<Component: Named>(&self) -> String {
        match self {
            Self::Usage => format!(
                "usage: {name} '<datom>'; the place is the one {name}.datom names in the configuration home",
                name = Component::name().0,
            ),
            Self::Configuration(refusal) => refusal.written(),
            Self::Place(error) => ClientFailure::Unplaced(Reason(error.to_string())).written(),
        }
    }
}
