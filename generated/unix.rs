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
pub trait AdmissionAccess {
    fn deadline(&self) -> std::time::Duration;
    fn frame_capacity(&self) -> core::primitive::usize;
    fn retry_delay(&self) -> std::time::Duration;
}
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(4643245159662185689i64),
    &[],
);
