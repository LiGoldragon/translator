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
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct Text(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for Text {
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
pub struct PasteCall {
    pub text: Text,
    pub timeout: process_call_library::Timeout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct FailedTool_Data {
    pub exit_code: process_call_library::ExitCode,
    pub standard_error: process_call_library::StandardError,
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
    Unstarted(process_call_library::Unstarted),
    Stopped(process_call_library::Stopped),
    TextNotTakenWhole,
    PasteExit(PasteExit),
    ProcessSignal(process_call_library::ProcessSignal),
}
#[rustfmt::skip]
const _: () = {
    fn assert_pastecall_processcallable<T: process_call_library::ProcessCallable>() {}
    let _ = assert_pastecall_processcallable::<PasteCall>;
};
#[rustfmt::skip]
impl ::signal::Contracted for Text {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3999612322451431982i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for PasteCall {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(9069065294319517279i64),
        &[
            <Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <::process_call_library::Timeout as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for PasteExit {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6661238028920352336i64),
        &[
            <::process_call_library::ExitCode as ::signal::Contracted>::CONTRACT_DIGEST,
            <::process_call_library::StandardError as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for PasteCallEnd {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-4361397388523122616i64),
        &[
            <::process_call_library::Unstarted as ::signal::Contracted>::CONTRACT_DIGEST,
            <::process_call_library::Stopped as ::signal::Contracted>::CONTRACT_DIGEST,
            <PasteExit as ::signal::Contracted>::CONTRACT_DIGEST,
            <::process_call_library::ProcessSignal as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
