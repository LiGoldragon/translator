#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    unused_extern_crates,
    clippy::type_complexity
)]
#[rustfmt::skip]
extern crate alloc;
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Endpoint {
    Public,
    Meta,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct NodeLimit(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct DepthLimit(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TextLimits {
    pub node_limit: NodeLimit,
    pub depth_limit: DepthLimit,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TranslatorBootstrap {
    pub place: shared_translator::Place,
    pub admission: nexus_exchange::Admission,
    pub text_limits: TextLimits,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct NexusExecutable(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for NexusExecutable {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct TranslatorExecutable(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for TranslatorExecutable {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Pairing {
    pub place: shared_translator::Place,
    pub nexus_executable: NexusExecutable,
    pub translator_executable: TranslatorExecutable,
    pub admission: nexus_exchange::Admission,
    pub text_limits: TextLimits,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct LaunchFailure(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for LaunchFailure {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum PairStopped {
    Terminated,
    Interrupted,
}
#[rustfmt::skip]
pub trait EmissionAnswering: crate::translating::Translator {
    type Emission: crate::calling::EmissionRestoring;
    type Outcome: signal::Signalizable;
    fn emitted(
        &self,
        input: Self::Emission,
    ) -> core::result::Result<Self::Outcome, nexus::Unobserved>;
}
#[rustfmt::skip]
pub trait BootstrapReading: Sized {
    fn read_standard_input() -> core::result::Result<Self, crate::error::TranslatorError>
    where
        Self: Sized;
}
#[rustfmt::skip]
pub trait FreshInstance: Sized {
    fn fresh() -> core::result::Result<Self, crate::error::TranslatorError>
    where
        Self: Sized;
}
#[rustfmt::skip]
pub trait Budgeting {
    type Budget;
    fn budget(&self) -> Self::Budget;
}
#[rustfmt::skip]
pub trait PairReading: Sized {
    fn from_arguments(
        input: alloc::vec::Vec<alloc::string::String>,
    ) -> core::result::Result<Self, LaunchFailure>
    where
        Self: Sized;
}
#[rustfmt::skip]
pub trait PairRunning {
    fn launch(input: Self) -> core::result::Result<PairStopped, LaunchFailure>
    where
        Self: Sized;
}
#[rustfmt::skip]
pub trait IntegerArguments {
    fn integer<N: std::convert::AsRef<core::primitive::str>>(
        &mut self,
        input: N,
    ) -> core::result::Result<i64, LaunchFailure>;
}
#[rustfmt::skip]
pub trait TranslatorServing {
    fn serve<N: std::borrow::Borrow<TranslatorBootstrap>>(
        input_0: Self,
        input_1: N,
    ) -> core::result::Result<std::convert::Infallible, crate::error::TranslatorError>
    where
        Self: Sized;
}
#[rustfmt::skip]
pub trait Translating: crate::translating::Translator {
    type PublicCall: translator_contract::Enveloping;
    type MetaCall: translator_contract::Enveloping;
    type Emission: crate::calling::EmissionRestoring + translator_contract::Emittable;
}
#[rustfmt::skip]
pub trait TranslatorRunning {
    fn run(
        input: Self,
    ) -> core::result::Result<std::convert::Infallible, crate::error::TranslatorError>
    where
        Self: Sized;
}
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(8374410677131985351i64),
    &[
        ::shared_translator::DIGEST,
        ::nexus_exchange::DIGEST,
        ::nexus_serving::DIGEST,
        ::nexus::DIGEST,
        ::signal::DIGEST,
        ::translator_contract::DIGEST,
    ],
);
