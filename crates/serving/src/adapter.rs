//! A Nexus's translator, whole.
//!
//! What a translator names is its Nexus ([`Translator`]) and, beside it, the
//! two calls its Nexus's sockets answer and its emission ([`Translating`]).
//! Everything else is the serving's, written once for every Nexus: every
//! input, ordinary and meta, is read from text and carried whole to the Nexus
//! in its call, every answer is written back as text, and every emission is
//! answered with the outcome it emits. What a Nexus writes by hand is each
//! emission's own way of being emitted, on the emission itself.
//!
//! `Translating` is declared in `ethos/serving.ethos` with the bounds Ethos
//! says: each call is [`Enveloping`], and the emission is restored and
//! [`Emittable`]. What a lane needs beyond them is asked where the lane is
//! implemented, below: a call carries the translator's Caller and is answered
//! by the Nexus, its input reads from text and its output writes as text, and
//! an emission's outcome is sent as Signal.
//!
//! [`Translator`]: crate::translating::Translator

use std::convert::Infallible;

use datom_codec::{Composing, Datomizable};
use nexus::Unobserved;
use nexus_serving::{BootstrapReturn, BootstrapReturning};
use shared_translator::Caller;
use signal::Signalizable;
use translator_contract::{Answered, Emittable, Enveloping, NexusFailure};

use crate::bootstrap::BootstrapReading;
use crate::calling::NexusCalling;
use crate::error::TranslatorError;
use crate::generated::{EmissionAnswering, TranslatorBootstrap};
pub use crate::generated::{Translating, TranslatorRunning};
use crate::server::PairServing;
use crate::translating::{MetaTranslating, PublicTranslating};

/// The call the public socket of `Own`'s Nexus answers.
type PublicCall<Own> = <Own as Translating>::PublicCall;

/// The call the meta socket of `Own`'s Nexus answers.
type MetaCall<Own> = <Own as Translating>::MetaCall;

/// The emission `Own`'s Nexus sends.
type Emission<Own> = <Own as Translating>::Emission;

/// The contract's input `Call` carries.
type Input<Call> = <Call as Enveloping>::Input;

/// What a Nexus socket answers `Call` with.
type Response<Call> = <Call as Enveloping>::Response;

/// The contract's output `Call` is answered with.
type Output<Call> = <Response<Call> as Answered>::Output;

/// The ordinary text lane of a translator that names its public call: the
/// call's own input is the query, and its answer's output is written back.
impl<Own> PublicTranslating for Own
where
    Own: Translating,
    PublicCall<Own>: Enveloping<Caller = Caller> + NexusCalling<Response<PublicCall<Own>>>,
    Input<PublicCall<Own>>: Composing,
    Output<PublicCall<Own>>: Datomizable,
{
    type PublicInput = Input<PublicCall<Own>>;
    type PublicOutput = Output<PublicCall<Own>>;
    type PublicCall = PublicCall<Own>;
    type PublicResponse = Response<PublicCall<Own>>;

    fn public_call(caller: Caller, input: Self::PublicInput) -> Self::PublicCall {
        Enveloping::enveloped(caller, input)
    }

    fn public_answered(response: Self::PublicResponse) -> Result<Self::PublicOutput, NexusFailure> {
        Answered::answered(response)
    }
}

/// The meta text lane of a translator that names its meta call, as the
/// ordinary one.
impl<Own> MetaTranslating for Own
where
    Own: Translating,
    MetaCall<Own>: Enveloping<Caller = Caller> + NexusCalling<Response<MetaCall<Own>>>,
    Input<MetaCall<Own>>: Composing,
    Output<MetaCall<Own>>: Datomizable,
{
    type MetaInput = Input<MetaCall<Own>>;
    type MetaOutput = Output<MetaCall<Own>>;
    type MetaCall = MetaCall<Own>;
    type MetaResponse = Response<MetaCall<Own>>;

    fn meta_call(caller: Caller, input: Self::MetaInput) -> Self::MetaCall {
        Enveloping::enveloped(caller, input)
    }

    fn meta_answered(response: Self::MetaResponse) -> Result<Self::MetaOutput, NexusFailure> {
        Answered::answered(response)
    }
}

/// The emission lane of a translator that names its emission: the emission
/// is emitted, and its outcome is the answer.
impl<Own> EmissionAnswering for Own
where
    Own: Translating,
    <Emission<Own> as Emittable>::Outcome: Signalizable,
{
    type Emission = Emission<Own>;
    type Outcome = <Emission<Own> as Emittable>::Outcome;

    fn emitted(&self, emission: Self::Emission) -> Result<Self::Outcome, Unobserved> {
        emission.emit()
    }
}

/// A translator's whole run, the body of its `main`: the one bootstrap frame
/// the pair launcher writes on standard input is read, and both translator
/// sockets of the place it names are served. It ends only when the ordinary
/// listener fails.
impl<Served: PairServing> TranslatorRunning for Served {
    fn run(translator: Self) -> Result<Infallible, TranslatorError> {
        let launcher = BootstrapReturn::from_bootstrap_channel(&std::io::stdin())
            .map_err(TranslatorError::Io)?;
        let bootstrap = TranslatorBootstrap::read_standard_input()?;
        translator.serve_pair(&bootstrap, launcher)
    }
}
