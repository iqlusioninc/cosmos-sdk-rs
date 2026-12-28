//! Bounded integers and fixed-point arithmetic for Cosmos SDK applications.
//!
//! [`Int`] and [`Uint`] accept magnitudes up to 256 bits. [`LegacyDec`] uses
//! 18 decimal places. The types implement the Go SDK's JSON and protobuf
//! custom type encodings. Arithmetic reports a [`MathError`] when Go would
//! panic. An empty protobuf field decodes to zero.
//!
//! The conformance suite uses vectors from `cosmossdk.io/math` v1.5.3.

mod dec;
mod int;
mod uint;

pub use dec::LegacyDec;
pub use int::Int;
pub use uint::Uint;

pub mod parse;

use std::sync::LazyLock;

use num_bigint::{BigInt, BigUint, Sign};
use num_integer::Integer as _;

/// Number of decimal places in a Cosmos SDK `LegacyDec`.
pub const LEGACY_PRECISION: u32 = 18;
/// Maximum magnitude bits of a Cosmos SDK integer.
pub const MAX_BIT_LEN: u64 = 256;

/// Scale of an SDK `LegacyDec`.
pub static LEGACY_SCALE: LazyLock<BigUint> =
    LazyLock::new(|| BigUint::from(10u8).pow(LEGACY_PRECISION));
/// Scale of an Osmosis `BigDec`.
pub static DOUBLE_SCALE: LazyLock<BigUint> = LazyLock::new(|| &*LEGACY_SCALE * &*LEGACY_SCALE);

/// Precision of an operand. The scale is always positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// SDK `LegacyDec`, 18 places.
    Legacy,
    /// Osmosis `BigDec`, 36 places.
    Double,
}

impl Precision {
    fn unit(self) -> &'static BigUint {
        match self {
            Self::Legacy => &LEGACY_SCALE,
            Self::Double => &DOUBLE_SCALE,
        }
    }

    /// Drop one scale factor and round to the nearest integer, ties to even.
    #[must_use]
    pub fn round_unsigned(self, value: &BigUint) -> BigUint {
        let unit = self.unit();
        let (mut quotient, remainder) = value.div_rem(unit);
        let twice = remainder << 1usize;
        if &twice > unit || (&twice == unit && quotient.is_odd()) {
            quotient += 1u8;
        }
        quotient
    }

    /// Signed `chopPrecisionAndRound`. Negative halfway cases also round
    /// to the nearest even integer.
    #[must_use]
    pub fn round(self, value: &BigInt) -> BigInt {
        BigInt::from_biguint(value.sign(), self.round_unsigned(value.magnitude()))
    }

    /// Divide scaled magnitudes, keeping one extra scale of digits before
    /// rounding ties to even. The inputs and result all have this precision.
    /// Callers enforce the numeric bounds of the enclosing decimal type.
    ///
    /// # Errors
    /// Returns a division error for a zero denominator.
    pub fn quotient_unsigned(self, numerator: &BigUint, denominator: &BigUint) -> Result<BigUint> {
        if denominator.bits() == 0 {
            return Err(MathError::DivideByZero);
        }
        let unit = self.unit();
        let digits = numerator * unit * unit / denominator;
        Ok(self.round_unsigned(&digits))
    }

    /// Signed fixed-point division with the same intermediate truncation
    /// as the SDK and Osmosis. The calling type checks the result's range.
    ///
    /// # Errors
    /// Returns a division error for a zero denominator.
    pub fn quotient(self, numerator: &BigInt, denominator: &BigInt) -> Result<BigInt> {
        let sign = numerator.sign() * denominator.sign();
        let magnitude = self.quotient_unsigned(numerator.magnitude(), denominator.magnitude())?;
        Ok(BigInt::from_biguint(sign, magnitude))
    }

    /// Signed `chopPrecisionAndRoundUp`. The quotient rounds toward
    /// positive infinity, so negative fractions truncate toward zero.
    #[must_use]
    pub fn round_up(self, value: &BigInt) -> BigInt {
        let (mut quotient, remainder) = value.magnitude().div_rem(self.unit());
        if value.sign() == Sign::Plus && remainder.bits() != 0 {
            quotient += 1u8;
        }
        BigInt::from_biguint(value.sign(), quotient)
    }
}

/// Parses `text` like Go `(*big.Int).UnmarshalText` (`SetString(text, 0)`:
/// optional sign, `0x`/`0b`/`0o`/`0` prefixes, `_` separators), without a
/// range check; `None` where Go fails.
#[must_use]
pub fn parse_big_int_text(text: &[u8]) -> Option<num_bigint::BigInt> {
    parse::parse_go_big_int(text, parse::Base::Auto)
}

/// Errors returned by the math types. Each variant corresponds to an error or
/// panic in the Go implementation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MathError {
    /// Go `ErrIntOverflow` / `"Int overflow"` panics: a result exceeds the
    /// type's range.
    #[error("integer overflow")]
    IntOverflow,
    /// Go's checked `ErrDivideByZero` error.
    #[error("divide by zero")]
    DivideByZero,
    /// The string is not a valid Go integer literal (`SetString(s, 0)` failed).
    #[error("cannot convert {0:?} to big.Int")]
    InvalidInt(String),
    /// The integer has more than [`MAX_BIT_LEN`] bits.
    #[error("integer out of range; max: {MAX_BIT_LEN} bits")]
    IntOutOfRange,
    /// A [`Uint`] was constructed from a negative value.
    #[error("non-positive integer")]
    NegativeUint,
    /// Go `ErrLegacyEmptyDecimalStr`.
    #[error("decimal string cannot be empty")]
    EmptyDecimalStr,
    /// Go `ErrLegacyInvalidDecimalLength`.
    #[error("invalid decimal length")]
    InvalidDecimalLength,
    /// Go `ErrLegacyInvalidDecimalStr` (including Go's "out of range" wrap).
    #[error("invalid decimal string")]
    InvalidDecimalStr,
    /// The decimal string has more than [`LEGACY_PRECISION`] fractional
    /// digits, with Go's text (`LegacyNewDecFromStr`, cosmossdk.io/math
    /// v1.4.0 and v1.5.3): the string without its sign, then
    /// `LegacyPrecision - lenDecs`, which is negative.
    #[error(
        "value '{value}' exceeds max precision by -{excess_places} decimal places: max precision {LEGACY_PRECISION}"
    )]
    ExcessPrecision {
        /// The decimal string after its leading `-`, if it has one.
        value: String,
        /// The fractional digits beyond [`LEGACY_PRECISION`].
        excess_places: usize,
    },
    /// The digits of a decimal string could not be parsed in base 10.
    #[error("failed to set decimal string with base 10: {0}")]
    InvalidDecimalDigits(String),
    /// A decimal value is outside `±(2^256 * 10^18 - 1)` (scaled).
    #[error("decimal out of range")]
    DecOutOfRange,
    /// A precision argument outside `0..=18`.
    #[error("invalid precision {0}")]
    InvalidPrecision(i64),
    /// A conversion to `i64` / `u64` is out of bounds.
    #[error("value out of bound")]
    ConversionOutOfRange,
    /// A JSON value was not a string.
    #[error("invalid JSON: {0}")]
    Json(String),
}

impl MathError {
    /// Error text for callers modelling the underlying Go `big.Int`
    /// division panic. The SDK's checked methods return a distinct message
    /// through [`std::fmt::Display`].
    #[must_use]
    pub fn panic_message(&self) -> String {
        match self {
            Self::DivideByZero => "division by zero".to_owned(),
            _ => self.to_string(),
        }
    }
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, MathError>;

/// Converts a proto3-JSON / amino-JSON `LegacyDec` string (the contents of the
/// JSON string, without quotes, e.g. `"0.001"`) into the gogoproto
/// `customtype` binary encoding (`LegacyDec.Marshal()`, e.g.
/// `b"1000000000000000"`).
///
/// Mirrors Go's `LegacyDec.UnmarshalJSON` followed by `LegacyDec.Marshal`.
///
/// # Errors
/// Rejects invalid decimal syntax, excess precision and values outside the SDK range.
pub fn legacy_dec_json_to_proto_bytes(s: &str) -> Result<Vec<u8>> {
    Ok(LegacyDec::from_str_go(s)?.marshal())
}

/// Converts a JSON `Int` string (contents of the JSON string, without quotes)
/// into the gogoproto `customtype` binary encoding (`Int.Marshal()`).
///
/// Mirrors Go's `Int.UnmarshalJSON` followed by `Int.Marshal`; like Go it
/// accepts integer literal syntax such as `0x10`.
///
/// # Errors
/// Rejects invalid integer literals and magnitudes over 256 bits.
pub fn int_json_to_proto_bytes(s: &str) -> Result<Vec<u8>> {
    Ok(Int::parse(s)?.marshal())
}

/// Decodes a JSON document that must be a string (or `null`, which Go decodes
/// to the empty string).
fn json_string(bz: &[u8]) -> Result<String> {
    let v: Option<String> =
        serde_json::from_slice(bz).map_err(|e| MathError::Json(e.to_string()))?;
    Ok(v.unwrap_or_default())
}

/// Encodes `s` as a JSON string.
fn to_json_string(s: &str) -> String {
    // Digits, '-' and '.' never need escaping.
    format!("\"{s}\"")
}
