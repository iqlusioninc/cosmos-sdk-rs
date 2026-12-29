//! Allocation of current validator rewards in `IncrementValidatorPeriod`.

use cosmos_sdk_math::{Int, LegacyDec, Result};

use crate::{DecCoin, add, quo_truncate, safe_sub};

/// How current rewards contribute to the next historical ratio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeriodIncrease<'a> {
    /// The truncated increase per validator token.
    PerToken(Vec<DecCoin>),
    /// No tokens remain. Move the rewards and use an empty increase.
    CommunityPool(CommunityTransfer<'a>),
}

/// A transfer of all current rewards from validator outstanding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommunityTransfer<'a>(&'a [DecCoin]);

/// Full replacement balances, in keeper write order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RewardBalance {
    /// Community coins in the fee pool.
    CommunityPool(Vec<DecCoin>),
    /// Outstanding rewards after the reallocation.
    Outstanding(Vec<DecCoin>),
}

/// Route current rewards before opening the next historical record.
/// Only the zero-token path needs to read the fee pool and outstanding.
///
/// # Errors
/// Returns a decimal arithmetic error if a reward ratio overflows.
pub fn period_increase<'a>(tokens: &Int, rewards: &'a [DecCoin]) -> Result<PeriodIncrease<'a>> {
    if tokens.is_zero() {
        return Ok(PeriodIncrease::CommunityPool(CommunityTransfer(rewards)));
    }
    let ratio = quo_truncate(rewards, &LegacyDec::from_int(tokens))?;
    Ok(PeriodIncrease::PerToken(ratio))
}

impl CommunityTransfer<'_> {
    /// Compute both balances before the first write. The SDK writes
    /// both records even when the validator has no current rewards.
    /// A negative outstanding balance yields `None` for the caller to
    /// report as the native keeper's negative coin error.
    ///
    /// # Errors
    /// Returns the first decimal overflow in keeper order.
    pub fn balances(
        self,
        community_pool: &[DecCoin],
        outstanding: &[DecCoin],
    ) -> Result<Option<[RewardBalance; 2]>> {
        let credited = add(community_pool, self.0)?;
        let (remaining, negative) = safe_sub(outstanding, self.0)?;
        Ok((!negative).then_some([
            RewardBalance::CommunityPool(credited),
            RewardBalance::Outstanding(remaining),
        ]))
    }
}
