//! Validator stake charges in the SDK staking keeper.

use super::{PowerReduction, UnbondingEntry};
use cosmos_sdk_math::{Int, LegacyDec, Result};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

impl PowerReduction {
    /// Convert infraction power to a token target before reading the validator.
    /// The caller rejects negative factors with its release's error.
    ///
    /// # Errors
    /// Returns the first error converting power or multiplying decimals.
    pub fn slash_target(&self, power: i64, factor: &LegacyDec) -> Result<Int> {
        let amount = self.tokens(power)?;
        Ok(LegacyDec::from_int(&amount)
            .checked_mul(factor)?
            .truncate_int())
    }
}

/// The charge left on the validator after accounting for historical stake.
#[derive(Debug, PartialEq, Eq)]
pub struct ValidatorSlash {
    /// Tokens to remove, capped by the validator's current balance.
    pub burn: Int,
    /// Effective fraction for the distribution hook, rounded up to 18 places.
    /// No hook runs on an empty validator.
    pub fraction: Option<LegacyDec>,
}

/// Subtract the amounts assessed on unbonding and redelegation entries
/// from the initial target before calling this function. The remainder
/// can be negative. A zero charge skips the final validator writes in
/// all supported releases except v0.46.
///
/// # Errors
/// Returns an arithmetic error if the effective fraction cannot be represented.
pub fn validator_slash(
    sdk: SdkVersion,
    remaining: Int,
    tokens: &Int,
) -> Result<Option<ValidatorSlash>> {
    let burn = remaining.min(tokens.clone()).max(Int::zero());
    if burn.is_zero() && sdk != SdkVersion::Celestia(CelestiaSdk::V0_46) {
        return Ok(None);
    }
    let fraction = if tokens.is_positive() {
        let ratio =
            LegacyDec::from_int(&burn).checked_quo_round_up(&LegacyDec::from_int(tokens))?;
        Some(ratio.min(LegacyDec::one()))
    } else {
        None
    };
    Ok(Some(ValidatorSlash { burn, fraction }))
}

/// Per-delegation accounting for the staking keeper's unbonding scan.
/// The amount deducted from the validator's target can exceed what the
/// unbonding pool still holds after previous slashes.
#[derive(Debug)]
pub struct UnbondingSlash<'a> {
    window: SlashWindow,
    factor: &'a LegacyDec,
    assessed: Int,
    burned: Int,
}

impl<'a> UnbondingSlash<'a> {
    /// Start one delegation at block time in Unix nanoseconds.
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
            assessed: Int::zero(),
            burned: Int::zero(),
        }
    }

    /// Visit entries in stored order. On Some, replace the current
    /// balance and persist the delegation before visiting the next entry.
    /// The legacy keeper does not support holds.
    ///
    /// # Errors
    /// Returns the first arithmetic error in the keeper's order. Discard
    /// the operation on any error, including a failure to write a record.
    pub fn apply(&mut self, entry: UnbondingEntry<'_>, on_hold: bool) -> Result<Option<Int>> {
        if !self
            .window
            .eligible(entry.creation_height, entry.completion_ns, on_hold)
        {
            return Ok(None);
        }
        let amount = self
            .factor
            .checked_mul_int(entry.initial_balance)?
            .truncate_int();
        self.assessed = self.assessed.checked_add(&amount)?;
        let debit = entry.balance.min(&amount);
        if debit.is_zero() {
            return Ok(None);
        }
        self.burned = self.burned.checked_add(debit)?;
        entry.balance.checked_sub(debit).map(Some)
    }

    /// Deduct this uncapped amount from the remaining validator target.
    #[must_use]
    pub fn assessed(&self) -> &Int {
        &self.assessed
    }

    /// Burn this amount from the not-bonded pool once after the scan.
    #[must_use]
    pub fn burned(&self) -> &Int {
        &self.burned
    }
}

// Redelegations and pending withdrawals have the same eligibility
// boundary, including the legacy keeper's lack of unbonding holds.
#[derive(Clone, Copy, Debug)]
pub(super) struct SlashWindow {
    sdk: SdkVersion,
    infraction_height: i64,
    now_ns: i128,
}

impl SlashWindow {
    pub(super) fn new(sdk: SdkVersion, infraction_height: i64, now_ns: i128) -> Self {
        Self {
            sdk,
            infraction_height,
            now_ns,
        }
    }

    pub(super) fn legacy(self) -> bool {
        self.sdk == SdkVersion::Celestia(CelestiaSdk::V0_46)
    }

    pub(super) fn eligible(self, height: i64, completion: i128, on_hold: bool) -> bool {
        height >= self.infraction_height
            && (completion > self.now_ns || (on_hold && !self.legacy()))
    }
}
