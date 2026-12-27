//! Numeric operations common to Cosmos SDK ports.
//!
//! The application owns the signed and unsigned limits for each amount,
//! checked arithmetic and wire error text. This crate implements the Go
//! grammars and the fixed-point operations shared by those types.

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
