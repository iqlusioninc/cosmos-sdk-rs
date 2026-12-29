//! Initial self-bond and commission checks before the owner lookup.

use super::{CommissionError, Description, commission, commission_below_minimum};
use core::fmt;
use cosmos_sdk_math::{Int, LegacyDec, MathError};
use cosmos_sdk_version::SdkVersion;

/// Commission fields in a creation message. The wire form has SDK
/// decimal strings scaled by 10^18, with omitted values left empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InitialRates<T> {
    /// Proposed rate.
    pub rate: T,
    /// Validator's own maximum.
    pub max_rate: T,
    /// Maximum increase per edit.
    pub max_change_rate: T,
}

impl InitialRates<&str> {
    /// Decode and check a populated `CommissionRates` message. A missing
    /// field matters only if validation reaches it.
    ///
    /// # Errors
    /// Returns a wire decoding error or the first failed commission check.
    pub fn decode(self) -> Result<InitialRates<LegacyDec>, CreationError> {
        fn read(raw: &str) -> Result<Option<LegacyDec>, CreationError> {
            if raw.is_empty() {
                return Ok(None);
            }
            LegacyDec::unmarshal(raw.as_bytes())
                .map(Some)
                .map_err(CreationError::Number)
        }
        let rate = read(self.rate)?;
        let max_rate = read(self.max_rate)?.ok_or(CreationError::NilNumber)?;
        let change = read(self.max_change_rate)?;
        commission::check_maximum(&max_rate)?;
        let rate = rate.ok_or(CreationError::NilNumber)?;
        commission::check_rate(&rate, &max_rate)?;
        let max_change_rate = change.ok_or(CreationError::NilNumber)?;
        commission::check_change(&max_change_rate, &max_rate)?;
        Ok(InitialRates {
            rate,
            max_rate,
            max_change_rate,
        })
    }
}

/// Values approved by the stateless part of `MsgCreateValidator`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatorCreation {
    /// Unscaled SDK commission decimals.
    pub rates: InitialRates<LegacyDec>,
    /// Positive and covered by the requested self-delegation.
    pub min_self: Int,
}

impl ValidatorCreation {
    /// Call after the release-specific address checks. Supply `None` for
    /// a missing or invalid coin. The keeper checks its bond denomination
    /// and description lengths later, after both uniqueness lookups.
    ///
    /// # Errors
    /// Reports the first invalid request or malformed custom field.
    pub fn validate_basic(
        has_key: bool,
        amount: Option<&Int>,
        description: Description<'_>,
        rates: InitialRates<&str>,
        minimum: &str,
    ) -> Result<Self, CreationError> {
        use CreationError::InvalidRequest;
        if !has_key {
            return Err(CreationError::EmptyKey);
        }
        let amount = amount
            .filter(|v| v.is_positive())
            .ok_or(InvalidRequest("invalid delegation amount"))?;
        if description == Description::default() {
            return Err(InvalidRequest("empty description"));
        }
        if rates == InitialRates::default() {
            return Err(InvalidRequest("empty commission"));
        }
        let rates = rates.decode()?;
        if minimum.is_empty() {
            return Err(CreationError::NilNumber);
        }
        let min_self = Int::unmarshal(minimum.as_bytes()).map_err(CreationError::Number)?;
        if !min_self.is_positive() {
            return Err(InvalidRequest(
                "minimum self delegation must be a positive integer",
            ));
        }
        if amount < &min_self {
            return Err(CreationError::BelowMinimum);
        }
        Ok(Self { rates, min_self })
    }

    /// Check the initial rate against the staking parameter and the
    /// release's optional ceiling before looking up the operator.
    ///
    /// # Errors
    /// Propagates storage errors. Only policy failures go to `reject`.
    pub fn check_commission<E>(
        &self,
        sdk: SdkVersion,
        read_minimum: impl FnMut() -> Result<LegacyDec, E>,
        reject: impl FnOnce(CreationError) -> E,
    ) -> Result<(), E> {
        if let Some(minimum) = commission_below_minimum(sdk, &self.rates.rate, read_minimum)? {
            return Err(reject(CreationError::BelowFloor(minimum)));
        }
        if let Some(percent) = sdk.max_commission_rate_pct() {
            let cap = LegacyDec::from_percent(percent);
            if self.rates.rate > cap {
                // Go compares the proposed rate but reports MaxRate.
                return Err(reject(CreationError::AboveCap {
                    cap,
                    proposed: self.rates.max_rate.clone(),
                }));
            }
        }
        Ok(())
    }
}

/// The first rejected check before validator-owner lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreationError {
    /// The consensus key was absent.
    EmptyKey,
    /// SDK invalid-request prefix.
    InvalidRequest(&'static str),
    /// A custom numeric field was omitted and then accessed.
    NilNumber,
    /// The input failed custom-field decoding.
    Number(MathError),
    /// Invalid initial commission rates.
    Commission(CommissionError),
    /// Self-delegation is below the requested minimum.
    BelowMinimum,
    /// Rate below the keeper's parameter.
    BelowFloor(LegacyDec),
    /// Rate above the fork's ceiling.
    AboveCap {
        /// Release-specific limit.
        cap: LegacyDec,
        /// The maximum printed in the Go error.
        proposed: LegacyDec,
    },
}

impl From<CommissionError> for CreationError {
    fn from(value: CommissionError) -> Self {
        Self::Commission(value)
    }
}

impl CreationError {
    /// Codespace and code for an ordinary message rejection. Wire and
    /// recovery errors go through the application's own decoder or recovery.
    #[must_use]
    pub const fn abci(&self) -> Option<(&'static str, u32)> {
        use CommissionError as C;
        let code = match self {
            Self::InvalidRequest(_) => return Some(("sdk", 18)),
            Self::EmptyKey => 39,
            Self::BelowMinimum => 16,
            Self::BelowFloor(_) => 40,
            Self::AboveCap { .. } | Self::Commission(C::AboveMaximum) => 11,
            Self::Commission(C::Negative) => 9,
            Self::Commission(C::AboveOne) => 10,
            Self::Commission(C::TooSoon) => 12,
            Self::Commission(C::NegativeChange) => 13,
            Self::Commission(C::ChangeAboveMaximum) => 14,
            Self::Commission(C::IncreaseTooLarge) => 15,
            Self::NilNumber | Self::Number(_) | Self::Commission(C::Arithmetic(_)) => return None,
        };
        Some(("staking", code))
    }
}

impl fmt::Display for CreationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyKey => f.write_str("empty validator public key"),
            Self::InvalidRequest(reason) => write!(f, "{reason}: invalid request"),
            Self::NilNumber => {
                f.write_str("runtime error: invalid memory address or nil pointer dereference")
            }
            Self::Number(e) => e.fmt(f),
            Self::Commission(e) => e.fmt(f),
            Self::BelowMinimum => f.write_str(
                "validator's self delegation must be greater than their minimum self delegation",
            ),
            Self::BelowFloor(floor) => write!(
                f,
                "cannot set validator commission to less than minimum rate of {floor}: commission cannot be less than min rate"
            ),
            Self::AboveCap { cap, proposed } => write!(
                f,
                "cannot set validator commission rate to greater than maximum rate of {cap}, proposed {proposed}: {}",
                CommissionError::AboveMaximum
            ),
        }
    }
}

impl core::error::Error for CreationError {}
