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
    pub text: super::paste::Text,
    pub timeout: process_call_library::Timeout,
}
#[rustfmt::skip]
const _: () = {
    fn assert_pastecall_processcallable<T: process_call_library::ProcessCallable>() {}
    let _ = assert_pastecall_processcallable::<PasteCall>;
};
#[rustfmt::skip]
impl ::signal::Contracted for PasteCall {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(9069065294319517279i64),
        &[
            <super::paste::Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <::process_call_library::Timeout as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
