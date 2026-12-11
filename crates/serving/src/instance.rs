//! The identifier of one run of a Nexus, which its pair launcher draws.

use nexus_serving::InstanceId;

use crate::error::TranslatorError;
pub use crate::generated::FreshInstance;

/// A new identifier from the kernel's randomness: sixteen bytes, written as
/// thirty-two hexadecimal digits.
impl FreshInstance for InstanceId {
    fn fresh() -> Result<Self, TranslatorError> {
        let mut bytes = [0_u8; 16];
        let mut filled = 0;
        while filled < bytes.len() {
            let count = rustix::rand::getrandom(
                &mut bytes[filled..],
                rustix::rand::GetRandomFlags::empty(),
            )
            .map_err(|errno| TranslatorError::Io(errno.into()))?;
            if count == 0 {
                return Err(TranslatorError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "kernel randomness returned no bytes",
                )));
            }
            filled += count;
        }
        Ok(Self(
            bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
        ))
    }
}
