//! Bank keeper operations and balance compatibility.
//!
//! Bank balance values across the SDK's change from a serialized Coin
//! to a plain integer. The denomination for the returned amount comes
//! from the store key. Only stored balances allow a legacy Coin.

mod authorization;
mod debit;
mod multisend;
mod send;
mod supply;

pub use authorization::{RemainingLimit, SendDecision, SpendError};
pub use debit::{DebitError, debit_unlocked, spendable_coin};
pub use multisend::{MultiSendStep, RecipientText, multi_send};
pub use send::{SendStep, send_coins};
pub use supply::{SupplyChange, SupplyError, SupplyField, supply_of, supply_write};

use core::fmt;
use cosmos_sdk_math::{Int, MathError};
use prost::Message;

/// First denomination that the modern bank keeper disallows for sending.
///
/// Read parameters once for a nonempty request. Each denomination is
/// checked in input order until the first refusal. The caller supplies
/// the metered store reads or the corresponding authenticated queries.
/// Only an absent override inherits the default. Legacy v0.46 keeps
/// the entire list in a separate parameter subspace.
///
/// # Errors
///
/// Propagates an unavailable parameter or override without reading any
/// later denominations.
pub fn first_disabled<'a, S: ?Sized, E>(
    state: &mut S,
    denoms: impl IntoIterator<Item = &'a str>,
    read_default: impl FnOnce(&mut S) -> Result<bool, E>,
    mut read_override: impl FnMut(&mut S, &'a str) -> Result<Option<bool>, E>,
) -> Result<Option<&'a str>, E> {
    let mut denoms = denoms.into_iter().peekable();
    if denoms.peek().is_none() {
        return Ok(None);
    }
    let default = read_default(state)?;
    for denom in denoms {
        if !read_override(state, denom)?.unwrap_or(default) {
            return Ok(Some(denom));
        }
    }
    Ok(None)
}

const MAX_DIGITS: usize = 78;
const MAX_DENOM_BYTES: usize = 128;
// Tag and length for each field. A 128-byte denomination uses a two-byte length.
const MAX_COIN_BYTES: usize = 3 + MAX_DENOM_BYTES + 2 + MAX_DIGITS;

#[derive(Clone, Message)]
struct Coin {
    #[prost(string, tag = "1")]
    denom: String,
    #[prost(string, tag = "2")]
    amount: String,
}

/// A bank value could not be read under the selected policy.
#[derive(Debug)]
pub enum BalanceError {
    /// The integer parser rejected the amount.
    Amount(MathError),
    /// The legacy protobuf message could not be decoded.
    Wire(prost::DecodeError),
    /// The replay reader requires a canonical value.
    Invalid(&'static str),
}

impl fmt::Display for BalanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Amount(error) => error.fmt(f),
            Self::Wire(error) => error.fmt(f),
            Self::Invalid(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for BalanceError {}

/// Read a nonnegative integer with the exact decimal spelling the SDK writes.
///
/// # Errors
///
/// Rejects non-digits, leading zeroes, empty input and values above 256 bits.
pub fn canonical_amount(bytes: &[u8]) -> Result<Int, BalanceError> {
    if !(1..=MAX_DIGITS).contains(&bytes.len()) || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(BalanceError::Invalid("invalid token amount"));
    }
    if bytes.len() > 1 && bytes[0] == b'0' {
        return Err(BalanceError::Invalid("noncanonical token amount"));
    }
    Int::unmarshal(bytes).map_err(BalanceError::Amount)
}

/// Reading policy for the bank module's balance store.
///
/// All supported SDKs can encounter both formats. The choice of policy
/// belongs to the caller, independently of the SDK release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BalanceCodec {
    /// Keep the keeper's integer parser and protobuf fallback, including
    /// integer literals and unknown protobuf fields in historical state.
    Compatible,
    /// Require canonical unsigned decimal amounts and an exact legacy
    /// encoding, as used by the bounded Osmosis replay reader.
    Canonical,
}

impl BalanceCodec {
    /// Decode a present balance. The caller handles absence and store errors.
    ///
    /// # Errors
    ///
    /// Returns [`BalanceError`] if neither form is accepted by this reader.
    pub fn decode(self, bytes: &[u8]) -> Result<Int, BalanceError> {
        match self {
            Self::Compatible => {
                if let Some(amount) = core::str::from_utf8(bytes)
                    .ok()
                    .and_then(|s| Int::parse(s).ok())
                {
                    return Ok(amount);
                }
                let coin = Coin::decode(bytes).map_err(BalanceError::Wire)?;
                Int::parse(&coin.amount).map_err(BalanceError::Amount)
            }
            Self::Canonical => {
                // The SDK encodes the denomination first. Its protobuf
                // tag (0x0a) cannot be the first digit of a plain amount.
                if bytes.first() != Some(&0x0a) {
                    return canonical_amount(bytes);
                }
                if bytes.len() > MAX_COIN_BYTES {
                    return Err(BalanceError::Invalid("oversized bank coin"));
                }
                let coin = Coin::decode(bytes).map_err(BalanceError::Wire)?;
                if !(3..=MAX_DENOM_BYTES).contains(&coin.denom.len()) {
                    return Err(BalanceError::Invalid("invalid bank coin denomination"));
                }
                if coin.encode_to_vec() != bytes {
                    return Err(BalanceError::Invalid("noncanonical bank coin"));
                }
                canonical_amount(coin.amount.as_bytes())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BalanceCodec::{Canonical, Compatible},
        BalanceError, Coin, canonical_amount,
    };
    use cosmos_sdk_math::Int;
    use prost::Message;

    fn coin(denom: &str, amount: &str) -> Vec<u8> {
        Coin {
            denom: denom.into(),
            amount: amount.into(),
        }
        .encode_to_vec()
    }

    #[test]
    fn both_readers_decode_both_stored_formats() -> Result<(), BalanceError> {
        let max = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
        for s in ["0", "1", "9007199254740993", max] {
            let expected = Int::parse(s).map_err(BalanceError::Amount)?;
            for codec in [Canonical, Compatible] {
                assert_eq!(codec.decode(s.as_bytes())?, expected);
                assert_eq!(codec.decode(&coin("uatom", s))?, expected);
                assert_eq!(codec.decode(&coin(&"a".repeat(128), s))?, expected);
            }
        }
        assert!(canonical_amount(&coin("uosmo", "5")).is_err());
        Ok(())
    }

    #[test]
    fn compatibility_does_not_weaken_the_canonical_reader() -> Result<(), BalanceError> {
        for s in ["010", "-3", "+4", "0xff", "10_000"] {
            let expected = Int::parse(s).map_err(BalanceError::Amount)?;
            for bytes in [s.as_bytes().to_vec(), coin("utia", s)] {
                assert_eq!(Compatible.decode(&bytes)?, expected);
                assert!(Canonical.decode(&bytes).is_err());
            }
        }
        let mut extended = coin("uosmo", "42");
        extended.extend_from_slice(&[24, 1]);
        assert_eq!(Compatible.decode(&extended)?, Int::from_u64(42));
        assert!(Canonical.decode(&extended).is_err());
        Ok(())
    }

    #[test]
    fn malformed_balances_are_distinct_from_absent_balances() {
        for bytes in [
            b"".as_slice(),
            b"\x0a\x04abc",
            b"\x0a\x03abc\x12\x01x",
            &[b'9'; 78],
        ] {
            assert!(Canonical.decode(bytes).is_err());
            assert!(Compatible.decode(bytes).is_err());
        }
        assert!(Canonical.decode(&coin("ab", "1")).is_err());
        assert!(Canonical.decode(&coin(&"a".repeat(129), "1")).is_err());
        assert!(Canonical.decode(&[0x0a; 212]).is_err());
    }
}
