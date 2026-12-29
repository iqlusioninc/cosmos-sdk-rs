//! Message validation before validator lookup and the final self-bond check.

use super::Description;
use core::fmt;
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Optional fields of `MsgEditValidator`, in their keeper validation order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatorEdit {
    /// Requested minimum self-delegation.
    pub min_self: Option<Int>,
    /// Requested commission rate.
    pub rate: Option<LegacyDec>,
}

impl ValidatorEdit {
    /// Run the stateless checks after decoding the operator address. Read
    /// custom protobuf fields lazily so a malformed later field cannot
    /// mask an earlier error. A missing field leaves that value unchanged.
    ///
    /// # Errors
    ///
    /// Propagates field errors. `invalid` wraps SDK invalid requests.
    pub fn validate_basic<E>(
        description: Description<'_>,
        read_min_self: impl FnOnce() -> Result<Option<Int>, E>,
        read_rate: impl FnOnce() -> Result<Option<LegacyDec>, E>,
        invalid: impl FnOnce(&'static str) -> E,
    ) -> Result<Self, E> {
        if description == Description::default() {
            return Err(invalid("empty description"));
        }
        let min_self = read_min_self()?;
        if min_self.as_ref().is_some_and(|v| !v.is_positive()) {
            return Err(invalid(
                "minimum self delegation must be a positive integer",
            ));
        }
        let rate = read_rate()?;
        if rate
            .as_ref()
            .is_some_and(|r| *r > LegacyDec::one() || r.is_negative())
        {
            return Err(invalid(
                "commission rate must be between 0 and 1 (inclusive)",
            ));
        }
        Ok(Self { min_self, rate })
    }

    /// Check message-level bounds before loading the validator. SDK
    /// v0.46 waits until the keeper updates commission. Later versions
    /// read the chain minimum now and again in the keeper after checking
    /// elapsed time, validator limits and the permitted increase.
    ///
    /// # Errors
    ///
    /// Propagates the parameter read failure or returns the first
    /// invalid request. Omitted rates never trigger the read.
    pub fn check_commission<E>(
        &self,
        sdk: SdkVersion,
        read_minimum: impl FnOnce() -> Result<LegacyDec, E>,
        invalid: impl FnOnce(String) -> E,
    ) -> Result<(), E> {
        let Some(rate) = &self.rate else {
            return Ok(());
        };
        if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            return Ok(());
        }
        let minimum = read_minimum()?;
        if rate < &minimum {
            return Err(invalid(format!(
                "commission rate cannot be less than the min commission rate {minimum}"
            )));
        }
        if let Some(percent) = sdk.max_commission_rate_pct() {
            let maximum = LegacyDec::from_percent(percent);
            if rate > &maximum {
                return Err(invalid(format!(
                    "commission rate cannot be greater than the max commission rate {maximum}, proposed: {rate}"
                )));
            }
        }
        Ok(())
    }

    /// Run the final comparison after commission changes and their hooks.
    ///
    /// # Errors
    ///
    /// The proposed value must increase and fit the validator's tokens.
    pub fn check_minimum(&self, previous: &Int, tokens: &Int) -> Result<(), MinimumError> {
        if let Some(minimum) = &self.min_self {
            if minimum <= previous {
                return Err(MinimumError::NotIncreased);
            }
            if minimum > tokens {
                return Err(MinimumError::AboveTokens);
            }
        }
        Ok(())
    }
}

/// Staking keeper errors for an updated self-delegation minimum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinimumError {
    /// The validator cannot retain or decrease the previous threshold.
    NotIncreased,
    /// The threshold exceeds the validator's total stake.
    AboveTokens,
}

impl MinimumError {
    /// ABCI error code in the staking codespace.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::NotIncreased => 17,
            Self::AboveTokens => 16,
        }
    }
}

impl fmt::Display for MinimumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The SDK's original wording is part of the error response.
        f.write_str(match self {
            Self::NotIncreased => "minimum self delegation cannot be decrease",
            Self::AboveTokens => {
                "validator's self delegation must be greater than their minimum self delegation"
            }
        })
    }
}
impl core::error::Error for MinimumError {}
