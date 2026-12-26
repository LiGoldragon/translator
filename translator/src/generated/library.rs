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
pub struct MetaSocket(pub nexus::Socket);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TuningSocket(pub nexus::Socket);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TranslatorSockets {
    pub socket: nexus::Socket,
    pub meta_socket: MetaSocket,
    pub tuning_socket: TuningSocket,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Untranslated {
    Unreadable(datom_codec::Error),
    NexusUnobserved(nexus::Unobserved),
}
#[rustfmt::skip]
pub trait Emittable {
    type Outcome;
    fn emit(&self) -> core::result::Result<Self::Outcome, nexus::Unobserved>;
}
#[rustfmt::skip]
impl ::signal::Contracted for TranslatorSockets {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1007838146162499017i64),
        &[
            <::nexus::Socket as ::signal::Contracted>::CONTRACT_DIGEST,
            <MetaSocket as ::signal::Contracted>::CONTRACT_DIGEST,
            <TuningSocket as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for MetaSocket {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3086962790340047005i64),
        &[<::nexus::Socket as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for TuningSocket {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-2569644315894279963i64),
        &[<::nexus::Socket as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Untranslated {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7127379437260666213i64),
        &[<::nexus::Unobserved as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
