//! Redelegation accounting for the staking keeper. The keeper owns the
//! destination records, the unbond hooks and the bank writes.

use super::slash::SlashWindow;
use super::{BondStatus, UnbondingEntry};
use cosmos_sdk_math::{Int, LegacyDec, MathError, Result};
use cosmos_sdk_version::SdkVersion;

/// Source fields for one stored redelegation.
#[derive(Clone, Copy, Debug)]
pub struct RedelegationEntry<'a> {
    /// Block at which this stake moved.
    pub creation_height: i64,
    /// Deadline in Unix nanoseconds.
    pub completion_ns: i128,
    /// Whether the unbonding hold count is positive.
    pub on_hold: bool,
    /// Tokens moved before any subsequent slashing.
    pub initial_balance: &'a Int,
    /// Shares issued by the destination validator.
    pub shares_dst: &'a LegacyDec,
}

/// Final amounts returned by one keeper scan.
#[derive(Debug, PartialEq, Eq)]
pub struct RedelegationTotals {
    /// Deduct from the source validator's target, even if unrecoverable.
    pub assessed: Int,
    /// Burn first from the bonded pool.
    pub bonded: Int,
    /// Burn next from the not-bonded pool, including pending withdrawals.
    pub not_bonded: Int,
}

/// The running totals for a single redelegation.
#[derive(Debug)]
pub struct RedelegationSlash<'a> {
    window: SlashWindow,
    factor: &'a LegacyDec,
    totals: RedelegationTotals,
}

impl<'a> RedelegationSlash<'a> {
    /// Start at block time in Unix nanoseconds.
    #[must_use]
    pub fn new(
        sdk: SdkVersion,
        infraction_height: i64,
        now_ns: i128,
        factor: &'a LegacyDec,
    ) -> Self {
        Self {
            window: SlashWindow::new(sdk, infraction_height, now_ns),
            factor,
            totals: RedelegationTotals {
                assessed: Int::zero(),
                bonded: Int::zero(),
                not_bonded: Int::zero(),
            },
        }
    }

    /// Charge the original stake before looking up destination balances.
    /// Visit entries in storage order and discard the scan on any error.
    ///
    /// # Errors
    /// Returns the first multiplication or sum overflow.
    pub fn assess<'b>(
        &'b mut self,
        entry: RedelegationEntry<'b>,
    ) -> Result<Option<RedelegationDebit<'b>>> {
        if !self
            .window
            .eligible(entry.creation_height, entry.completion_ns, entry.on_hold)
        {
            return Ok(None);
        }
        let amount = self
            .factor
            .checked_mul_int(entry.initial_balance)?
            .truncate_int();
        self.totals.assessed = self.totals.assessed.checked_add(&amount)?;
        Ok(Some(RedelegationDebit {
            window: self.window,
            remaining: amount,
            not_bonded: &mut self.totals.not_bonded,
            factor: self.factor,
            shares_dst: entry.shares_dst,
        }))
    }

    /// Account for the actual tokens returned by the destination's
    /// unbond operation, using its status *after* the operation.
    ///
    /// # Errors
    /// Fails on an unknown status or overflow in that pool's total.
    pub fn record_unbond(
        &mut self,
        status: BondStatus,
        tokens: &Int,
    ) -> std::result::Result<(), BurnError> {
        let pool = match status {
            BondStatus::Bonded => &mut self.totals.bonded,
            BondStatus::Unbonded | BondStatus::Unbonding => &mut self.totals.not_bonded,
            BondStatus::Unspecified => return Err(BurnError::UnknownStatus),
        };
        *pool = pool.checked_add(tokens).map_err(BurnError::Arithmetic)?;
        Ok(())
    }

    /// Return the amounts to burn and the source assessment.
    #[must_use]
    pub fn finish(self) -> RedelegationTotals {
        self.totals
    }
}

/// One eligible entry. A pending withdrawal can fully discharge this
/// entry, but it cannot reduce the source assessment.
#[derive(Debug)]
pub struct RedelegationDebit<'a> {
    window: SlashWindow,
    remaining: Int,
    not_bonded: &'a mut Int,
    factor: &'a LegacyDec,
    shares_dst: &'a LegacyDec,
}

impl RedelegationDebit<'_> {
    /// Whether to load pending withdrawals for this entry. The legacy
    /// keeper skips this read. Later keepers read even for zero amounts.
    #[must_use]
    pub fn check_unbonding(&self) -> bool {
        !self.window.legacy()
    }

    /// For each pending withdrawal, write a returned balance to the
    /// delegation before visiting the next one.
    ///
    /// # Errors
    /// Returns an arithmetic error in the SDK debit order.
    pub fn apply(&mut self, entry: UnbondingEntry<'_>, on_hold: bool) -> Result<Option<Int>> {
        if !self.check_unbonding()
            || !self
                .window
                .eligible(entry.creation_height, entry.completion_ns, on_hold)
        {
            return Ok(None);
        }
        let amount = entry.balance.min(&self.remaining);
        if amount.is_zero() {
            return Ok(None);
        }
        let remaining = self.remaining.checked_sub(amount)?;
        let burn = self.not_bonded.checked_add(amount)?;
        let balance = entry.balance.checked_sub(amount)?;
        self.remaining = remaining;
        *self.not_bonded = burn;
        Ok(Some(balance))
    }

    /// Return the shares to cap at the current delegation. The SDK
    /// multiplies original destination shares even after a partial debit.
    /// Only a full debit skips unbonding, and only on modern keepers.
    ///
    /// # Errors
    /// Propagates multiplication overflow even if no tokens remain.
    pub fn shares(self) -> Result<Option<LegacyDec>> {
        let shares = self.factor.checked_mul(self.shares_dst)?;
        if shares.is_zero() || (self.check_unbonding() && self.remaining.is_zero()) {
            return Ok(None);
        }
        Ok(Some(shares))
    }
}

/// Failure while attributing an unbond to a staking pool.
#[derive(Debug)]
pub enum BurnError {
    /// The returned validator has no staking pool.
    UnknownStatus,
    /// Adding the payout exceeded the SDK integer range.
    Arithmetic(MathError),
}

impl std::fmt::Display for BurnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownStatus => f.write_str("unknown validator status"),
            Self::Arithmetic(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for BurnError {}
