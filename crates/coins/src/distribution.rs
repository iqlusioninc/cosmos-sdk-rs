//! Validator allocations, reward periods and delegation withdrawals.
//!
//! The caller supplies the tax and total voting power, looks up validators
//! in commit order and sends the undistributed remainder to the community
//! pool. A zero-power commit goes directly to that pool.

mod accrual;
mod commission;
mod increase;
mod lookup;
mod payout;
mod period;
mod reference;
mod slash;
mod starting;
mod voters;

pub use accrual::{AccrualError, DelegationRewards};
pub use commission::{
    Commission, CommissionStep, RemovalStep, ValidatorRemoval, validator_commission,
    validator_removal,
};
pub use increase::{CommunityTransfer, PeriodIncrease, RewardBalance, period_increase};
pub use lookup::{WithdrawalError, WithdrawalSource, withdrawal_source};
pub use payout::{Payment, Settlement, Split, Trigger, Withdrawal, split_commission, withdrawal};
pub use period::{Period, PeriodError, requires_history};
pub use reference::{ReferenceError, acquire_reference, release_reference};
pub use slash::{RetainError, SlashError, SlashKeeper, record_slash, slash_event_value};
pub use starting::StartingInfo;

pub use voters::AllocationError;

use cosmos_sdk_math::{LegacyDec, Result};

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

use crate::{DecCoin, mul_truncate};

/// Which distribution keeper path runs at the start of a block.
/// The proposer for the next block is always recorded, including on
/// deferred heights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockAllocation {
    /// Leave the fee collector untouched.
    Deferred,
    /// Reserve the previous proposer's share, then distribute to voters.
    PreviousProposer,
    /// Distribute to voters after subtracting the community tax.
    Voters,
}

impl BlockAllocation {
    /// Select fee movement using the length of the previous vote list.
    /// Celestia v0.53.11 keeps fees in the collector on the first block
    /// after restoring an export, even if its height is greater than one.
    /// A nonempty list with zero total voting power still runs allocation.
    #[must_use]
    pub const fn for_commit(sdk: SdkVersion, height: i64, vote_count: usize) -> Self {
        if vote_count == 0 && matches!(sdk, SdkVersion::Celestia(CelestiaSdk::V0_53_11)) {
            return Self::Deferred;
        }
        Self::for_height(sdk, height)
    }

    /// The height schedule given a nonempty previous commit. Use
    /// [`Self::for_commit`] when votes may be absent.
    #[must_use]
    pub const fn for_height(sdk: SdkVersion, height: i64) -> Self {
        if height <= 1 {
            return Self::Deferred;
        }
        match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => Self::PreviousProposer,
            SdkVersion::OsmosisV0_50_14V30 if height % 50 != 0 => Self::Deferred,
            SdkVersion::Celestia(_)
            | SdkVersion::OsmosisV0_50_14V30
            | SdkVersion::UpstreamV0_53_9 => Self::Voters,
        }
    }
}

/// Voter rewards before partitioning them by consensus power.
#[derive(Debug, Clone)]
pub struct Allocation {
    budget: Vec<DecCoin>,
    total_power: LegacyDec,
}

impl Allocation {
    /// Reserve the community tax before sharing fees among voters.
    ///
    /// # Errors
    /// Returns any arithmetic error from the multiplier or the fee products.
    pub fn new(fees: &[DecCoin], tax: &LegacyDec, total_power: i64) -> Result<Self> {
        Self::with_proposer(fees, tax, &LegacyDec::zero(), total_power)
    }

    /// SDK v0.46 reserves the previous proposer's share before subtracting
    /// the community tax. The caller separately credits the proposer if it
    /// exists and reads the tax at the original point in the keeper.
    ///
    /// # Errors
    /// Returns any arithmetic error from the multiplier or the fee products.
    pub fn with_proposer(
        fees: &[DecCoin],
        tax: &LegacyDec,
        proposer: &LegacyDec,
        total_power: i64,
    ) -> Result<Self> {
        let multiplier = LegacyDec::one().checked_sub(proposer)?.checked_sub(tax)?;
        Ok(Self {
            budget: mul_truncate(fees, &multiplier)?,
            total_power: LegacyDec::new(total_power),
        })
    }

    /// Calculate one validator's reward. Truncate the fraction first and
    /// then truncate each product. Combining those steps changes the result.
    ///
    /// # Errors
    /// Returns a division-by-zero error for an empty voting set or an
    /// overflow when a fraction or product is outside the SDK range.
    pub fn reward(&self, power: i64) -> Result<Vec<DecCoin>> {
        let share = LegacyDec::new(power).checked_quo_truncate(&self.total_power)?;
        mul_truncate(&self.budget, &share)
    }
}

/// Rewards accrued between two cumulative reward ratios. A negative
/// stake or a decrease in any ratio yields None. Applications supply the
/// corresponding keeper error and decide when the ratios can be read.
///
/// # Errors
/// Returns the first overflowing difference, product or sum.
pub fn between(
    start: &[DecCoin],
    end: &[DecCoin],
    stake: &LegacyDec,
) -> Result<Option<Vec<DecCoin>>> {
    if stake.is_negative() {
        return Ok(None);
    }
    let (delta, negative) = crate::safe_sub(end, start)?;
    if negative {
        return Ok(None);
    }
    mul_truncate(&delta, stake).map(Some)
}

/// Apply one slash, truncating before processing the next reward period.
///
/// # Errors
/// Returns an overflow if the multiplier or result exceeds the SDK range.
pub fn after_slash(stake: &LegacyDec, fraction: &LegacyDec) -> Result<LegacyDec> {
    stake.checked_mul_truncate(&LegacyDec::one().checked_sub(fraction)?)
}

/// Compare the stake reconstructed from slash events with the current
/// delegation. Only an excess of up to three decimal atoms is rounded
/// down to the current stake. A larger excess yields None.
///
/// # Errors
/// Returns an overflow if the SDK's upper tolerance cannot be represented.
pub fn reconcile_stake(calculated: LegacyDec, current: &LegacyDec) -> Result<Option<LegacyDec>> {
    if calculated <= *current {
        return Ok(Some(calculated));
    }
    let tolerance = LegacyDec::smallest().checked_mul_int64(3)?;
    let maximum = current.checked_add(&tolerance)?;
    Ok((calculated <= maximum).then(|| current.clone()))
}
