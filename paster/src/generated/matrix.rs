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
pub struct Matrix {
    pub nexus_sockets: nexus::NexusSockets,
    pub translator_socket: nexus::TranslatorSocket,
    pub timeout: process_call_library::Timeout,
}
#[rustfmt::skip]
impl ::signal::Contracted for Matrix {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6717575763380998270i64),
        &[
            <::nexus::NexusSockets as ::signal::Contracted>::CONTRACT_DIGEST,
            <::nexus::TranslatorSocket as ::signal::Contracted>::CONTRACT_DIGEST,
            <::process_call_library::Timeout as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
