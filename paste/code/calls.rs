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
pub struct PasteCall {
    pub text: translator::Text,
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
pub enum PasteExit {
    Delivered,
    WrongArguments,
    NoFocusedWindow,
    FocusUnknown,
    FocusMoved,
    FailedTool(FailedTool_Data),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum PasteCallEnd {
    Untuned,
    Unstarted(translator::Unstarted),
    Stopped(translator::Stopped),
    TextNotTakenWhole,
    PasteExit(PasteExit),
    ProcessSignal(translator::ProcessSignal),
}
#[rustfmt::skip]
const _: () = {
    fn assert_pastecall_processcallable<T: translator::ProcessCallable>() {}
    let _ = assert_pastecall_processcallable::<PasteCall>;
};
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(-6316378960737061236i64),
    &[::translator::DIGEST],
);
