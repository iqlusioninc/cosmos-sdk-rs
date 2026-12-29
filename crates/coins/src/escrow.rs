//! ICS-20 total escrow values used by ibc-go v8 and v10.
//!
//! Callers choose the store and denomination key, enforce application amount
//! bounds and translate errors into chain-specific responses.

use core::fmt;
use prost::Message;

#[derive(Clone, Message)]
struct IntProto {
    #[prost(string, tag = "1")]
    int: String,
}

/// Invalid decimal input for an escrow write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidAmount {
    /// A sign without digits or a non-decimal character.
    Malformed,
    /// A nonzero value with a minus sign.
    Negative,
}

impl fmt::Display for InvalidAmount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "invalid escrow amount",
            Self::Negative => "negative escrow amount",
        })
    }
}

impl std::error::Error for InvalidAmount {}

/// Encode a canonical integer or request deletion of a zero total.
///
/// # Errors
/// Returns an error for malformed or negative amounts.
pub fn record(input: &str) -> Result<Option<Vec<u8>>, InvalidAmount> {
    let digits = input.strip_prefix(['-', '+']).unwrap_or(input);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(InvalidAmount::Malformed);
    }
    let amount = digits.trim_start_matches('0');
    if amount.is_empty() {
        return Ok(None);
    }
    if input.starts_with('-') {
        return Err(InvalidAmount::Negative);
    }
    Ok(Some(
        IntProto {
            int: amount.to_owned(),
        }
        .encode_to_vec(),
    ))
}

/// Read one denomination. The keeper treats absent and empty values as zero.
///
/// # Errors
/// Returns a decoding error for invalid protobuf bytes.
pub fn total(value: Option<&[u8]>) -> Result<String, prost::DecodeError> {
    match value {
        None | Some([]) => Ok("0".to_owned()),
        Some(bytes) => decode_entry(bytes),
    }
}

/// Read one entry while iterating a prefix. An empty message has the
/// protobuf default string, without a single-denomination lookup fallback.
///
/// # Errors
/// Returns a decoding error for invalid protobuf bytes.
pub fn decode_entry(value: &[u8]) -> Result<String, prost::DecodeError> {
    Ok(IntProto::decode(value)?.int)
}

/// Read the total for bounded replay. Refuse to discard unmodeled fields
/// when the caller later writes back an updated balance.
///
/// # Errors
/// Rejects invalid or noncanonical protobuf fields, and any amount other
/// than a canonical unsigned decimal integer within the SDK's range.
pub fn canonical_total(
    value: Option<&[u8]>,
) -> Result<cosmos_sdk_math::Int, crate::bank::BalanceError> {
    use crate::bank::{BalanceError, canonical_amount};

    let Some(bytes) = value.filter(|bytes| !bytes.is_empty()) else {
        return Ok(cosmos_sdk_math::Int::zero());
    };
    let entry = IntProto::decode(bytes).map_err(BalanceError::Wire)?;
    let amount = canonical_amount(entry.int.as_bytes())?;
    if entry.encode_to_vec() != bytes {
        return Err(BalanceError::Invalid("noncanonical escrow record"));
    }
    Ok(amount)
}
