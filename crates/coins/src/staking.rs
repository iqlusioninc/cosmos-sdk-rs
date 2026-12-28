//! Staking exchange rates from the Cosmos SDK validator type.
//!
//! Share and token arithmetic is checked at each SDK operation. In
//! particular, multiplying before dividing can overflow even when the
//! final result would fit.

use cosmos_sdk_math::{Int, LegacyDec, Result};

/// Default number of base token units per consensus power unit.
/// Each application decides whether to use this default.
pub const DEFAULT_POWER_REDUCTION: u64 = 1_000_000;

/// A validator's exchange rate before a delegation or redemption.
#[derive(Clone, Copy, Debug)]
pub struct ExchangeRate<'a> {
    /// Tokens delegated to the validator.
    pub tokens: &'a Int,
    /// Corresponding total supply of delegation shares.
    pub shares: &'a LegacyDec,
}

impl ExchangeRate<'_> {
    /// Whether the validator has outstanding shares with no backing tokens.
    #[must_use]
    pub fn is_invalid(self) -> bool {
        self.tokens.is_zero() && self.shares.is_positive()
    }

    /// Token value of a delegation, rounded to the nearest decimal atom.
    /// The SDK uses this rate to check the final stake after slashes.
    ///
    /// # Errors
    /// Returns an arithmetic error for overflow or zero total shares.
    pub fn tokens_from_shares(self, shares: &LegacyDec) -> Result<LegacyDec> {
        shares
            .checked_mul_int(self.tokens)?
            .checked_quo(self.shares)
    }

    /// Stake recorded at the start of a delegation reward period. This
    /// division truncates even when rounding would increase the value.
    ///
    /// # Errors
    /// Returns an arithmetic error for overflow or zero total shares.
    pub fn tokens_from_shares_truncated(self, shares: &LegacyDec) -> Result<LegacyDec> {
        shares
            .checked_mul_int(self.tokens)?
            .checked_quo_truncate(self.shares)
    }

    /// Share value of tokens at the existing exchange rate.
    ///
    /// # Errors
    /// Returns an arithmetic error for overflow or zero backing tokens.
    pub fn shares_from_tokens(self, amount: &Int) -> Result<LegacyDec> {
        self.shares
            .checked_mul_int(amount)?
            .checked_quo_int(self.tokens)
    }

    /// SDK conversion for truncated share estimates. Preserve its
    /// intermediate decimal denominator and range checks.
    ///
    /// # Errors
    /// Returns an arithmetic error for overflow or zero backing tokens.
    pub fn shares_from_tokens_truncated(self, amount: &Int) -> Result<LegacyDec> {
        self.shares
            .checked_mul_int(amount)?
            .checked_quo_truncate(&LegacyDec::from_int(self.tokens))
    }

    /// Shares issued by a delegation. A first delegation establishes a
    /// one-to-one exchange rate. Keepers validate the amount first.
    ///
    /// # Errors
    /// Returns an error on overflow or if existing shares have no backing.
    pub fn issued(self, amount: &Int) -> Result<LegacyDec> {
        if self.shares.is_zero() {
            return Ok(LegacyDec::from_int(amount));
        }
        self.shares_from_tokens(amount)
    }
}
