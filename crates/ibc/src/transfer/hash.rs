//! ICS-20 voucher names and denomination store keys.

use super::{DENOM_PREFIX, DENOM_TRACE_KEY};
use crate::IbcGo;
use alloc::vec::Vec;
use core::fmt;
use go_compat_hex::DecodeError;

/// Failures in Go's hex decoder and the Comet hash length check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceHashError {
    /// First non-hexadecimal byte.
    InvalidByte(u8),
    /// An incomplete final pair.
    OddLength,
    /// Decoded size in bytes.
    WrongSize(usize),
}

impl From<DecodeError> for TraceHashError {
    fn from(error: DecodeError) -> Self {
        match error {
            DecodeError::InvalidByte(b) => Self::InvalidByte(b),
            DecodeError::OddLength => Self::OddLength,
        }
    }
}

impl fmt::Display for TraceHashError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::OddLength => DecodeError::OddLength.fmt(f),
            Self::InvalidByte(b) => DecodeError::InvalidByte(b).fmt(f),
            Self::WrongSize(len) => write!(f, "expected size to be 32 bytes, got {len} bytes"),
        }
    }
}

impl core::error::Error for TraceHashError {}

/// Parse a bare transfer hash. The query helper permits the empty hash.
/// The local voucher name checker requires a nonempty suffix.
///
/// # Errors
/// Invalid digits take precedence even for odd or oversized input. Check
/// length before allocating the result, which is at most 32 bytes.
pub fn parse_hex_hash(input: &[u8]) -> Result<Vec<u8>, TraceHashError> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    if input.len() != 64 {
        let decoded_len = go_compat_hex::validate(input)?;
        return Err(TraceHashError::WrongSize(decoded_len));
    }
    go_compat_hex::decode(input).map_err(|failure| failure.error.into())
}

/// Error after the caller has checked its SDK's denomination syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoucherError<'a> {
    /// The prefix is present without a hash.
    Missing(&'a str),
    /// An invalid hash suffix.
    Invalid(&'a str, TraceHashError),
}

impl fmt::Display for VoucherError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(denom) => write!(
                f,
                "denomination should be prefixed with the format 'ibc/{{hash(trace + \"/\" + {denom})}}'"
            ),
            Self::Invalid(value, err) => write!(f, "invalid denom trace hash {value}: {err}"),
        }
    }
}

impl core::error::Error for VoucherError<'_> {}

/// Return the hash of a local voucher name or `None` for a native denom.
///
/// # Errors
/// A bare ibc prefix or a malformed ibc/ suffix is an error.
pub fn voucher_hash(denom: &str) -> Result<Option<Vec<u8>>, VoucherError<'_>> {
    if denom == DENOM_PREFIX {
        return Err(VoucherError::Missing(denom));
    }
    let Some(raw) = denom.strip_prefix("ibc/") else {
        return Ok(None);
    };
    if raw.trim().is_empty() {
        return Err(VoucherError::Missing(denom));
    }
    parse_hex_hash(raw.as_bytes())
        .map(Some)
        .map_err(|err| VoucherError::Invalid(raw, err))
}

impl IbcGo {
    /// Active transfer keeper prefix. v10 stores a structured denomination
    /// separately from the legacy v8 trace index.
    #[must_use]
    pub const fn denom_prefix(self) -> &'static [u8] {
        match self {
            Self::V8 => DENOM_TRACE_KEY,
            Self::V10 => &[0x03],
        }
    }

    /// Store key for a decoded denomination hash.
    #[must_use]
    pub fn denom_key(self, hash: &[u8]) -> Vec<u8> {
        [self.denom_prefix(), hash].concat()
    }
}
