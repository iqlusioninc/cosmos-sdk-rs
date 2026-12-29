//! Staking validator commission rates and the keeper's minimum-rate check.

use cosmos_sdk_math::{LegacyDec, MathError};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::fmt;

/// The three decimal fields of `staking.CommissionRates`.
#[derive(Clone, Copy, Debug)]
pub struct CommissionRates<'a> {
    /// Current or initial commission.
    pub rate: &'a LegacyDec,
    /// The validator's own ceiling, independent of any fork-wide cap.
    pub max_rate: &'a LegacyDec,
    /// Largest increase permitted in a single edit.
    pub max_change_rate: &'a LegacyDec,
}

/// The first rejected check in the SDK's commission validation order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommissionError {
    /// The maximum or the proposed rate is negative.
    Negative,
    /// The maximum exceeds one.
    AboveOne,
    /// The proposed rate exceeds the validator's maximum.
    AboveMaximum,
    /// The update is less than 24 hours after the previous one.
    TooSoon,
    /// The maximum change is negative.
    NegativeChange,
    /// The maximum change exceeds the maximum rate.
    ChangeAboveMaximum,
    /// The proposed increase exceeds the maximum change.
    IncreaseTooLarge,
    /// The SDK decimal difference overflowed.
    Arithmetic(MathError),
}

impl fmt::Display for CommissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Negative => "commission must be positive",
            Self::AboveOne => "commission cannot be more than 100%",
            Self::AboveMaximum => "commission cannot be more than the max rate",
            Self::TooSoon => "commission cannot be changed more than once in 24h",
            Self::NegativeChange => "commission change rate must be positive",
            Self::ChangeAboveMaximum => "commission change rate cannot be more than the max rate",
            Self::IncreaseTooLarge => "commission cannot be changed more than max change rate",
            Self::Arithmetic(error) => return f.write_str(&error.panic_message()),
        })
    }
}

impl std::error::Error for CommissionError {}

// A partially populated message can carry nil SDK decimals. The creation
// path must check each field before dereferencing the next one.
pub(super) fn check_maximum(maximum: &LegacyDec) -> Result<(), CommissionError> {
    if maximum.is_negative() {
        return Err(CommissionError::Negative);
    }
    if maximum > &LegacyDec::one() {
        return Err(CommissionError::AboveOne);
    }
    Ok(())
}

pub(super) fn check_rate(rate: &LegacyDec, maximum: &LegacyDec) -> Result<(), CommissionError> {
    if rate.is_negative() {
        return Err(CommissionError::Negative);
    }
    if rate > maximum {
        return Err(CommissionError::AboveMaximum);
    }
    Ok(())
}

pub(super) fn check_change(change: &LegacyDec, maximum: &LegacyDec) -> Result<(), CommissionError> {
    if change.is_negative() {
        return Err(CommissionError::NegativeChange);
    }
    if change > maximum {
        return Err(CommissionError::ChangeAboveMaximum);
    }
    Ok(())
}

impl CommissionRates<'_> {
    /// Check the initial rates as in `CommissionRates.Validate`.
    ///
    /// # Errors
    /// Returns the first invalid field, checking the maximum first.
    pub fn validate(self) -> Result<(), CommissionError> {
        check_maximum(self.max_rate)?;
        check_rate(self.rate, self.max_rate)?;
        check_change(self.max_change_rate, self.max_rate)
    }

    /// Apply `Commission.ValidateNewRate` using block time minus update time.
    /// The SDK limits the signed increase. A larger decrease can still pass.
    ///
    /// # Errors
    /// Rejects early changes, rates outside the validator's bounds,
    /// arithmetic overflow and excessive increases, in that order.
    pub fn validate_new_rate(
        self,
        proposed: &LegacyDec,
        elapsed_nanos: i64,
    ) -> Result<(), CommissionError> {
        const DAY_NANOS: i64 = 86_400_000_000_000;
        if elapsed_nanos < DAY_NANOS {
            return Err(CommissionError::TooSoon);
        }
        check_rate(proposed, self.max_rate)?;
        let increase = proposed
            .checked_sub(self.rate)
            .map_err(CommissionError::Arithmetic)?;
        if &increase > self.max_change_rate {
            return Err(CommissionError::IncreaseTooLarge);
        }
        Ok(())
    }
}

/// Return the minimum to report when a proposed commission is too low.
/// Call this after `validate_new_rate` in `UpdateValidatorCommission`.
/// v0.46 reads the parameter again when formatting the rejection.
///
/// # Errors
/// Propagates failures from either metered read.
pub fn commission_below_minimum<E>(
    sdk: SdkVersion,
    proposed: &LegacyDec,
    mut read: impl FnMut() -> Result<LegacyDec, E>,
) -> Result<Option<LegacyDec>, E> {
    let minimum = read()?;
    if proposed >= &minimum {
        return Ok(None);
    }
    match sdk {
        SdkVersion::Celestia(CelestiaSdk::V0_46) => read().map(Some),
        SdkVersion::Celestia(_) | SdkVersion::OsmosisV0_50_14V30 | SdkVersion::UpstreamV0_53_9 => {
            Ok(Some(minimum))
        }
    }
}
