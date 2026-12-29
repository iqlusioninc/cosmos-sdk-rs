//! Validator stake charges in the SDK staking keeper.

use super::PowerReduction;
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
