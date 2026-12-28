//! Delegation reward intervals in the SDK's F1 distribution keeper.

use core::fmt;
use cosmos_sdk_math::{LegacyDec, MathError};

use super::{after_slash, between, reconcile_stake};
use crate::{DecCoin, add};

/// A reward calculation starting at the delegation's last withdrawal.
/// The caller handles the same-height shortcut and drives the slash
/// iterator so that each callback runs before the next iterator charge.
#[derive(Debug)]
pub struct DelegationRewards {
    period: u64,
    stake: LegacyDec,
    accrued: Vec<DecCoin>,
}

/// Why the keeper could not calculate rewards.
#[derive(Debug, PartialEq, Eq)]
pub enum AccrualError<E> {
    /// The supplied history or slash could not be read.
    Source(E),
    /// A decimal operation failed.
    Math(MathError),
    /// The requested end precedes the last processed period.
    ReversedPeriod,
    /// The delegation has negative stake.
    NegativeStake,
    /// At least one cumulative reward ratio decreased.
    NegativeRewards,
    /// Reconstructed stake exceeded the current stake and rounding allowance.
    StakeMismatch,
}

impl<E: fmt::Display> fmt::Display for AccrualError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(e) => e.fmt(f),
            Self::Math(e) => e.fmt(f),
            Self::ReversedPeriod => {
                f.write_str("startingPeriod cannot be greater than endingPeriod")
            }
            Self::NegativeStake => f.write_str("stake should not be negative"),
            Self::NegativeRewards => f.write_str("negative rewards should not be possible"),
            Self::StakeMismatch => f.write_str("delegation stake mismatch"),
        }
    }
}

impl<E: fmt::Display + fmt::Debug> std::error::Error for AccrualError<E> {}

impl DelegationRewards {
    /// Start with the period and stake from `DelegatorStartingInfo`.
    #[must_use]
    pub const fn new(period: u64, stake: LegacyDec) -> Self {
        Self {
            period,
            stake,
            accrued: Vec::new(),
        }
    }

    // Read both boundaries even when the preceding interval just read
    // this start period. The SDK charges each read independently.
    fn through<E, R: AsRef<[DecCoin]>>(
        period: u64,
        end: u64,
        stake: &LegacyDec,
        accrued: &[DecCoin],
        mut history: impl FnMut(u64) -> Result<R, E>,
    ) -> Result<Vec<DecCoin>, AccrualError<E>> {
        if period > end {
            return Err(AccrualError::ReversedPeriod);
        }
        if stake.is_negative() {
            return Err(AccrualError::NegativeStake);
        }
        let start = history(period).map_err(AccrualError::Source)?;
        let last = history(end).map_err(AccrualError::Source)?;
        let delta = between(start.as_ref(), last.as_ref(), stake)
            .map_err(AccrualError::Math)?
            .ok_or(AccrualError::NegativeRewards)?;
        add(accrued, &delta).map_err(AccrualError::Math)
    }

    /// Process one event in store order. Ignore events at or before the
    /// last processed period. Accrue at the old stake, then truncate the
    /// remaining stake before starting the next interval.
    ///
    /// # Errors
    ///
    /// On a history, fraction or arithmetic error the previous period,
    /// stake and rewards remain intact.
    pub fn slash<E, R: AsRef<[DecCoin]>>(
        &mut self,
        period: u64,
        fraction: impl FnOnce() -> Result<LegacyDec, E>,
        history: impl FnMut(u64) -> Result<R, E>,
    ) -> Result<(), AccrualError<E>> {
        if period <= self.period {
            return Ok(());
        }
        let accrued = Self::through(self.period, period, &self.stake, &self.accrued, history)?;
        let fraction = fraction().map_err(AccrualError::Source)?;
        let stake = after_slash(&self.stake, &fraction).map_err(AccrualError::Math)?;
        *self = Self {
            period,
            stake,
            accrued,
        };
        Ok(())
    }

    /// Reconcile the reconstructed stake with the validator's current
    /// exchange rate before reading the last two history records.
    ///
    /// # Errors
    ///
    /// Returns a stake mismatch above the SDK rounding allowance, a
    /// history error or the first arithmetic failure.
    pub fn finish<E, R: AsRef<[DecCoin]>>(
        self,
        period: u64,
        current_stake: &LegacyDec,
        history: impl FnMut(u64) -> Result<R, E>,
    ) -> Result<Vec<DecCoin>, AccrualError<E>> {
        let stake = reconcile_stake(self.stake, current_stake)
            .map_err(AccrualError::Math)?
            .ok_or(AccrualError::StakeMismatch)?;
        Self::through(self.period, period, &stake, &self.accrued, history)
    }
}
