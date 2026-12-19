//! The one adapter: emit each effect and run the translator.

use std::convert::Infallible;

use nexus::Unobserved;
use signal::Signalizable;
use translator_contract::Emittable;

use crate::bootstrap::BootstrapReading;
use crate::error::TranslatorError;
use crate::generated::EmissionAnswering;
pub use crate::generated::{Translating, TranslatorRunning};
use crate::server::TranslatorServing;
use nexus_serving::TranslatorBootstrap;

/// The emission lane of a translator that names its emission: the emission
/// is emitted, and its outcome is the answer.
impl<Own> EmissionAnswering for Own
where
    Own: Translating,
    <Own::Emission as Emittable>::Outcome: Signalizable,
{
    type Emission = Own::Emission;
    type Outcome = <Own::Emission as Emittable>::Outcome;

    fn emitted(&self, emission: Self::Emission) -> Result<Self::Outcome, Unobserved> {
        emission.emit()
    }
}

/// A translator's whole run, the body of its `main`: the one bootstrap frame
/// the pair launcher writes on standard input is read, and both translator
/// sockets of the place it names are served. It ends only when the ordinary
/// listener fails.
impl<Served: TranslatorServing> TranslatorRunning for Served {
    fn run(translator: Self) -> Result<Infallible, TranslatorError> {
        Self::serve(translator, TranslatorBootstrap::read_standard_input()?)
    }
}
