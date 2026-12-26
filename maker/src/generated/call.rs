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
pub struct DesignFile(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for DesignFile {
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
pub struct Generate_Data {
    pub design_file_vector: alloc::vec::Vec<DesignFile>,
    pub code_directory: super::signal::CodeDirectory,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum GeneratorRequest {
    Generate(Generate_Data),
    Check(DesignFile),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct GeneratorCall {
    pub design_file_vector: alloc::vec::Vec<DesignFile>,
    pub code_directory: super::signal::CodeDirectory,
    pub timeout: process_call_library::Timeout,
}
#[rustfmt::skip]
const _: () = {
    fn assert_generatorcall_processcallable<T: process_call_library::ProcessCallable>() {}
    let _ = assert_generatorcall_processcallable::<GeneratorCall>;
};
#[rustfmt::skip]
impl ::signal::Contracted for DesignFile {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7420765016431257921i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for GeneratorRequest {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(8125222191109775384i64),
        &[
            <DesignFile as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::signal::CodeDirectory as ::signal::Contracted>::CONTRACT_DIGEST,
            <DesignFile as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for GeneratorCall {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3806899547565922581i64),
        &[
            <DesignFile as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::signal::CodeDirectory as ::signal::Contracted>::CONTRACT_DIGEST,
            <::process_call_library::Timeout as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
