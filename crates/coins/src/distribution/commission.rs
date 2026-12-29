//! Validator commission withdrawal shared by the SDK keepers.

use cosmos_sdk_math::{Int, Result};
use cosmos_sdk_version::SdkVersion;

use crate::DecCoin;

/// One store or bank operation during validator commission withdrawal.
#[derive(Debug, PartialEq, Eq)]
pub enum CommissionStep<'a, C> {
    /// Store the fractional remainder as the validator's accumulated commission.
    Retain(Vec<DecCoin>),
    /// Read and update outstanding rewards, subtracting only the whole coins.
    Debit(&'a C),
    /// Resolve the application's withdrawal address and pay the nonempty amount.
    Pay(&'a C),
}

/// Whole and fractional parts of a nonzero commission.
#[derive(Debug, PartialEq, Eq)]
pub struct Commission<T> {
    whole: Vec<T>,
    remainder: Vec<DecCoin>,
}

/// Split accumulated commission using the keeper's decimal truncation.
/// An all-zero record returns `None` for the SDK's no-commission error.
/// A nonzero record below one unit still causes two store writes.
///
/// # Errors
/// Returns the first arithmetic error during truncation.
pub fn validator_commission<T>(
    earned: &[DecCoin],
    make_coin: impl FnMut(&str, Int) -> T,
) -> Result<Option<Commission<T>>> {
    if earned.iter().all(DecCoin::is_zero) {
        return Ok(None);
    }
    let (whole, remainder) = crate::truncate(earned, make_coin)?;
    Ok(Some(Commission { whole, remainder }))
}

impl<T> Commission<T> {
    /// Wrap the whole coins in the application's collection type, then apply
    /// the two accounting writes before resolving a destination. The same
    /// collection is borrowed for both the debit and the optional bank send.
    ///
    /// # Errors
    /// Returns the first keeper error. The application owns rollback.
    pub fn settle<C, E>(
        self,
        wrap: impl FnOnce(Vec<T>) -> C,
        mut apply: impl FnMut(CommissionStep<'_, C>) -> std::result::Result<(), E>,
    ) -> std::result::Result<C, E> {
        let pay = !self.whole.is_empty();
        let amount = wrap(self.whole);
        apply(CommissionStep::Retain(self.remainder))?;
        apply(CommissionStep::Debit(&amount))?;
        if pay {
            apply(CommissionStep::Pay(&amount))?;
        }
        Ok(amount)
    }
}

/// Ordered distribution operations for a validator that leaves the store.
#[derive(Debug, PartialEq, Eq)]
pub enum RemovalStep<T> {
    /// Add the decimal amount, including a possible empty write.
    CommunityPool(Vec<DecCoin>),
    /// Resolve the operator's withdrawal destination. Earlier SDKs have
    /// already credited the fractional part. In v0.53.9 the destination
    /// handler owns the change and may redirect the entire payment.
    Withdraw {
        /// Whole commission coins.
        whole: Vec<T>,
        /// Decimal change to credit after the optional bank transfer.
        remainder: Vec<DecCoin>,
    },
    /// Delete exactly this validator record.
    Delete(Vec<u8>),
    /// Delete all records under this validator-specific prefix.
    DeletePrefix(Vec<u8>),
}

/// Commission and residual rewards at the end of the validator's lifetime.
#[derive(Debug, PartialEq, Eq)]
pub struct ValidatorRemoval<T> {
    sdk: SdkVersion,
    commission: Option<Commission<T>>,
    residual: Vec<DecCoin>,
}

/// Plan the distribution hook for a removed validator. Subtract the full
/// decimal commission from outstanding rewards before routing any payment.
/// Return None when that would leave a negative balance.
///
/// # Errors
/// Returns the first arithmetic error during subtraction or truncation.
pub fn validator_removal<T>(
    sdk: SdkVersion,
    outstanding: &[DecCoin],
    earned: &[DecCoin],
    make_coin: impl FnMut(&str, Int) -> T,
) -> Result<Option<ValidatorRemoval<T>>> {
    let residual = if earned.iter().all(DecCoin::is_zero) {
        outstanding.to_vec()
    } else {
        let (rest, negative) = crate::safe_sub(outstanding, earned)?;
        if negative {
            return Ok(None);
        }
        rest
    };
    let commission = validator_commission(earned, make_coin)?;
    Ok(Some(ValidatorRemoval {
        sdk,
        commission,
        residual,
    }))
}

impl<T> ValidatorRemoval<T> {
    /// Apply the staking hook in keeper order. The validator field includes
    /// its length byte. The application owns payout routing and rollback.
    ///
    /// # Errors
    /// Stops at the first keeper failure, including during prefix deletion.
    pub fn settle<E>(
        self,
        validator_field: &[u8],
        mut apply: impl FnMut(RemovalStep<T>) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        use RemovalStep::{CommunityPool, Delete, DeletePrefix, Withdraw};
        use cosmos_sdk_store::distribution as keys;

        if let Some(Commission { whole, remainder }) = self.commission {
            match self.sdk {
                SdkVersion::UpstreamV0_53_9 => apply(Withdraw { whole, remainder })?,
                SdkVersion::Celestia(_) | SdkVersion::OsmosisV0_50_14V30 => {
                    apply(CommunityPool(remainder))?;
                    if !whole.is_empty() {
                        apply(Withdraw {
                            whole,
                            remainder: Vec::new(),
                        })?;
                    }
                }
            }
        }
        apply(CommunityPool(self.residual))?;
        let key = |prefix| cosmos_sdk_store::address_key(prefix, validator_field);
        apply(Delete(key(keys::OUTSTANDING_REWARDS)))?;
        apply(Delete(key(keys::ACCUMULATED_COMMISSION)))?;
        apply(DeletePrefix(key(keys::SLASH_EVENT)))?;
        apply(DeletePrefix(key(keys::HISTORICAL_REWARDS)))?;
        apply(Delete(key(keys::CURRENT_REWARDS)))
    }
}
