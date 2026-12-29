//! Validation of x/slashing parameters and the SDK signing threshold.
//!
//! The keeper rounds the fraction only when reading the threshold. Keep
//! that operation separate from parameter updates and their validation.
use alloc::{format, string::String};
use core::fmt;
use cosmos_sdk_math::{LegacyDec, MathError};
use cosmos_sdk_types::time::go_duration_string;

/// Parameters as seen by the slashing validator. A missing decimal is a
/// nil SDK value, which is distinct from an explicitly encoded zero.
#[derive(Debug, Clone, Copy)]
pub struct Params<'a> {
    /// Number of blocks in a signing window.
    pub signed_blocks_window: i64,
    /// Fraction of votes required.
    pub min_signed_per_window: Option<&'a LegacyDec>,
    /// Keeper jail duration in nanoseconds.
    pub downtime_jail_duration_ns: i128,
    /// Fraction of stake slashed on double signing.
    pub slash_fraction_double_sign: Option<&'a LegacyDec>,
    /// Fraction of stake slashed on downtime.
    pub slash_fraction_downtime: Option<&'a LegacyDec>,
}

/// First failed parameter check in SDK order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidParams(String);

impl fmt::Display for InvalidParams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl core::error::Error for InvalidParams {}

impl Params<'_> {
    /// Apply `Params.Validate`, preserving the field names, order and error
    /// strings of the Go keeper. The v0.46 parameter subspace checks each
    /// concrete field separately and does not accept nil wire values here.
    ///
    /// # Errors
    ///
    /// Returns the first nonpositive window or jail duration, missing
    /// decimal, or fraction outside the inclusive range from zero to one.
    pub fn validate(&self) -> Result<(), InvalidParams> {
        if self.signed_blocks_window <= 0 {
            return Err(InvalidParams(format!(
                "signed blocks window must be positive: {}",
                self.signed_blocks_window
            )));
        }
        fraction("min signed per window", self.min_signed_per_window)?;
        if self.downtime_jail_duration_ns <= 0 {
            return Err(InvalidParams(format!(
                "downtime jail duration must be positive: {}",
                go_duration_string(self.downtime_jail_duration_ns)
            )));
        }
        fraction(
            "double sign slash fraction",
            self.slash_fraction_double_sign,
        )?;
        fraction("downtime slash fraction", self.slash_fraction_downtime)
    }
}

fn fraction(name: &str, value: Option<&LegacyDec>) -> Result<(), InvalidParams> {
    let value = value.ok_or_else(|| InvalidParams(format!("{name} cannot be nil: <nil>")))?;
    if value.is_negative() {
        return Err(InvalidParams(format!("{name} cannot be negative: {value}")));
    }
    if value > &LegacyDec::one() {
        return Err(InvalidParams(format!("{name} too large: {value}")));
    }
    Ok(())
}

/// Compute the minimum signed block count with `LegacyDec.MulInt64` and
/// `RoundInt64`. Exact halves round to the even integer.
///
/// # Errors
///
/// Returns a math error if the product or the rounded count overflows.
/// A validated signing fraction and a positive window always fit.
pub fn minimum_signed(window: i64, fraction: &LegacyDec) -> Result<i64, MathError> {
    fraction.checked_mul_int64(window)?.round_int64()
}
