//! Validator selection and token limits for x/staking grants.

use cosmos_sdk_math::{Int, MathError};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::fmt;

/// The mutually exclusive validator lists in a staking authorization.
/// Use an empty allow list if the grant carries neither field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidatorPolicy<'a> {
    /// Accept all validators if empty, otherwise only listed ones.
    Allow(&'a [String]),
    /// Reject listed validators.
    Deny(&'a [String]),
}

impl ValidatorPolicy<'_> {
    /// Compare address strings in stored order. The target for a
    /// redelegation is its destination. Charge before every comparison,
    /// including the first matching address, and stop on a match.
    ///
    /// # Errors
    /// Propagates the first metering error.
    pub fn permits<E>(
        self,
        validator: &str,
        mut charge: impl FnMut(u64) -> Result<(), E>,
    ) -> Result<bool, E> {
        let (list, allow) = match self {
            Self::Allow(addresses) => (addresses, true),
            Self::Deny(addresses) => (addresses, false),
        };
        for address in list {
            charge(crate::LIST_GAS_PER_ITERATION)?;
            if address == validator {
                return Ok(allow);
            }
        }
        Ok(!allow || list.is_empty())
    }
}

/// Changes returned by the SDK's `StakeAuthorization.Accept`. The
/// policy and the authorization type survive both kinds of update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StakeUpdate {
    /// Rewrite even an unlimited grant with unchanged fields.
    Unlimited,
    /// Rewrite the grant with this balance in the same denomination.
    Remaining(Int),
    /// Remove the exhausted grant and its expiry reference.
    Delete,
}

impl StakeUpdate {
    /// Deduct a message amount after the validator check succeeds.
    ///
    /// # Errors
    /// Returns the SDK coin subtraction error or an integer overflow.
    pub fn spend(
        sdk: SdkVersion,
        limit: Option<(&str, &Int)>,
        (denom, amount): (&str, &Int),
    ) -> Result<Self, StakeLimitError> {
        let Some((unit, max)) = limit else {
            return Ok(Self::Unlimited);
        };
        if unit != denom {
            return Err(StakeLimitError::Denomination(unit.into(), denom.into()));
        }
        let left = max
            .checked_sub(amount)
            .map_err(StakeLimitError::Arithmetic)?;
        if left.is_negative() {
            match sdk {
                SdkVersion::Celestia(CelestiaSdk::V0_46) => Err(StakeLimitError::LegacyNegative),
                _ => Err(StakeLimitError::Negative(left, unit.into())),
            }
        } else if left.is_zero() {
            Ok(Self::Delete)
        } else {
            Ok(Self::Remaining(left))
        }
    }
}

/// Failure during the grant's `Coin.SafeSub`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StakeLimitError {
    /// Stored and requested denominations, respectively.
    Denomination(String, String),
    /// SDK v0.46 omits the balance from this error.
    LegacyNegative,
    /// The subtraction would leave a negative balance.
    Negative(Int, String),
    /// The difference is outside the SDK integer range.
    Arithmetic(MathError),
}

impl fmt::Display for StakeLimitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Denomination(a, b) => write!(f, "invalid coin denoms: {a}, {b}"),
            Self::LegacyNegative => f.write_str("negative coin amount"),
            Self::Negative(n, unit) => write!(f, "negative coin amount: {n}{unit}"),
            Self::Arithmetic(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for StakeLimitError {}
