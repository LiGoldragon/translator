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
pub struct GeneratorCall {
    pub design_directory: super::maker::DesignDirectory,
    pub timeout: translator::Timeout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct FailedTool_Data {
    pub exit_code: translator::ExitCode,
    pub standard_error: translator::StandardError,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum GeneratorExit {
    Made(super::maker::CodeDirectory),
    DesignNotFound,
    DesignRefused(translator::StandardError),
    FailedTool(FailedTool_Data),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum GeneratorCallEnd {
    Untuned,
    Unstarted(translator::Unstarted),
    Stopped(translator::Stopped),
    GeneratorExit(GeneratorExit),
    ProcessSignal(translator::ProcessSignal),
}
#[rustfmt::skip]
const _: () = {
    fn assert_generatorcall_processcallable<T: translator::ProcessCallable>() {}
    let _ = assert_generatorcall_processcallable::<GeneratorCall>;
};
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(5632398904636362529i64),
    &[super::maker::DIGEST, ::translator::DIGEST],
);
