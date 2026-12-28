use cosmos_sdk_math::{Int, LegacyDec, Result};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

use crate::DecCoin;

/// Shares of one validator's allocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    /// Added to validator accumulated commission.
    pub commission: Vec<DecCoin>,
    /// Added to the current reward period for all delegations.
    pub shared: Vec<DecCoin>,
}

/// Round commission to nearest with ties to even, then give delegators
/// the difference. Rounding the two shares independently can lose an atom.
/// A negative remainder yields None so the caller can report the SDK error.
///
/// # Errors
/// Returns the first overflowing product or difference.
pub fn split_commission(tokens: &[DecCoin], rate: &LegacyDec) -> Result<Option<Split>> {
    let commission = crate::mul(tokens, rate)?;
    let (shared, negative) = crate::safe_sub(tokens, &commission)?;
    Ok((!negative).then_some(Split { commission, shared }))
}

/// Reason for closing a delegator's current reward period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// The delegator requested a withdrawal.
    Explicit,
    /// Staking is about to change this delegation's shares.
    BeforeSharesChange,
}

/// Action on the whole coins before updating outstanding rewards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payment {
    /// No whole coins. Leave any earlier accrual untouched.
    None,
    /// Transfer the new whole coins to the keeper's chosen destination.
    Direct,
    /// Add the whole coins to this delegator's accrued balance.
    Accrue,
    /// Include the accrued balance in the payment and clear its record.
    WithAccrued,
}

/// One operation after handling the payment.
#[derive(Debug, PartialEq, Eq)]
pub enum Settlement {
    /// Subtract the capped decimal reward from validator outstanding.
    Debit(Vec<DecCoin>),
    /// Add the remaining decimals to the community pool.
    CommunityPool(Vec<DecCoin>),
}

/// Payout and subsequent accounting for one delegator and validator.
#[derive(Debug, PartialEq, Eq)]
pub struct Withdrawal<T> {
    sdk: SdkVersion,
    debit: Vec<DecCoin>,
    /// Whole coins in the application's representation.
    pub whole: Vec<T>,
    /// Instructions for the bank or accrual keeper.
    pub payment: Payment,
    /// Credit to the community pool. A keeper redirecting a payment to
    /// the pool can add its whole coins here before settlement.
    pub remainder: Vec<DecCoin>,
}

impl<T> Withdrawal<T> {
    /// Apply writes in the release's keeper order. The v0.53.9 destination
    /// handler skips the pool entirely when there is no change. Earlier
    /// releases still read and write that store entry for integral rewards.
    ///
    /// # Errors
    /// Stops at the first failed keeper operation.
    pub fn settle<E>(
        self,
        mut apply: impl FnMut(Settlement) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        if self.sdk == SdkVersion::UpstreamV0_53_9 {
            if !self.remainder.iter().all(DecCoin::is_zero) {
                apply(Settlement::CommunityPool(self.remainder))?;
            }
            apply(Settlement::Debit(self.debit))
        } else {
            apply(Settlement::Debit(self.debit))?;
            apply(Settlement::CommunityPool(self.remainder))
        }
    }
}

/// Cap rewards per denomination before truncating to bank coins. Keep
/// destination resolution and chain-specific vesting in the app.
///
/// # Errors
/// Returns an arithmetic error if the SDK decimal split overflows.
pub fn withdrawal<T>(
    sdk: SdkVersion,
    trigger: Trigger,
    earned: &[DecCoin],
    outstanding: &[DecCoin],
    make_coin: impl FnMut(&str, Int) -> T,
) -> Result<Withdrawal<T>> {
    let debit = crate::intersect(earned, outstanding);
    let (whole, remainder) = crate::truncate(&debit, make_coin)?;
    let payment = if whole.is_empty() {
        Payment::None
    } else {
        match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46)
            | SdkVersion::OsmosisV0_50_14V30
            | SdkVersion::UpstreamV0_53_9 => Payment::Direct,
            SdkVersion::Celestia(_) => match trigger {
                Trigger::Explicit => Payment::WithAccrued,
                Trigger::BeforeSharesChange => Payment::Accrue,
            },
        }
    };
    Ok(Withdrawal {
        sdk,
        debit,
        whole,
        payment,
        remainder,
    })
}
