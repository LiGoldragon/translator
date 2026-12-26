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
    pub makings_kept: super::meta::MakingsKept,
    pub makings: Makings,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Makings(pub alloc::vec::Vec<Making>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Making {
    pub nexus_name: super::signal::NexusName,
    pub design_directory: super::signal::DesignDirectory,
    pub code_directory: super::signal::CodeDirectory,
}
#[rustfmt::skip]
impl ::signal::Contracted for Matrix {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(5663033802175351915i64),
        &[
            <::nexus::NexusSockets as ::signal::Contracted>::CONTRACT_DIGEST,
            <::nexus::TranslatorSocket as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::meta::MakingsKept as ::signal::Contracted>::CONTRACT_DIGEST,
            <Makings as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Makings {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(6471668651422785252i64),
        &[<Making as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Making {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2641191351570057850i64),
        &[
            <super::signal::NexusName as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::signal::DesignDirectory as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::signal::CodeDirectory as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
