//! Cosmos SDK staking exchange rates, voting power and delegation changes.
//!
//! Share and token arithmetic is checked at each SDK operation. In
//! particular, multiplying before dividing can overflow even when the
//! final result would fit.

mod authorization;
mod cancellation;
mod charge;
mod commission;
mod completion;
mod creation;
mod description;
mod edit;
mod pools;
mod power;
mod redelegation;
mod selection;
mod slash;
mod unjail;

pub use authorization::{StakeLimitError, StakeUpdate, ValidatorPolicy};

pub use cancellation::{Cancellation, CancellationError, UnbondingEntry, cancel_unbonding};
pub use charge::{SlashCharge, SlashError, SlashKeeper};
pub use commission::{CommissionError, CommissionRates, commission_below_minimum};
pub use completion::{
    RemovalError, ValidatorCompletion, ValidatorQueue, ValidatorStep, check_removal,
};
use cosmos_sdk_math::{Int, LegacyDec, MathError, Result};
pub use creation::{CreationError, InitialRates, ValidatorCreation};
pub use description::{Description, DescriptionLength, KEEP_DESCRIPTION};
pub use edit::{MinimumError, ValidatorEdit};
pub use pools::{
    BONDED_POOL, BondStatus, DelegationError, DelegationTransfer, NOT_BONDED_POOL,
    delegation_transfer,
};

pub use power::{IndexedPower, LastPower, PowerDelta, PowerUpdates};
pub use redelegation::{
    BurnError, RedelegationDebit, RedelegationEntry, RedelegationSlash, RedelegationTotals,
};
pub use selection::{PoolTransfer, RankDecision, RankError, ValidatorChanges, ValidatorSelection};
pub use slash::{UnbondingSlash, ValidatorSlash, validator_slash};
pub use unjail::{UnjailError, check_unjail_signing, check_unjail_stake};

/// Default number of base token units per consensus power unit.
/// Each application decides whether to use this default.
pub const DEFAULT_POWER_REDUCTION: u64 = 1_000_000;

/// Number of the chain's base token units per consensus voting power.
/// A chain can replace the SDK default independently of its SDK release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerReduction {
    /// The reduction configured by the chain.
    pub units: Int,
}

impl Default for PowerReduction {
    fn default() -> Self {
        Self {
            units: Int::from_u64(DEFAULT_POWER_REDUCTION),
        }
    }
}

impl PowerReduction {
    /// `TokensToConsensusPower` rounds toward zero before checking the
    /// signed integer bound. The staking index uses this even for candidates
    /// outside the active set.
    ///
    /// # Errors
    /// Returns an arithmetic error for a zero reduction or an out-of-range
    /// result.
    pub fn potential(&self, tokens: &Int) -> Result<i64> {
        tokens
            .checked_quo(&self.units)?
            .to_i64()
            .ok_or(MathError::ConversionOutOfRange)
    }

    /// `Validator.ConsensusPower` skips the conversion for inactive validators.
    ///
    /// # Errors
    /// Propagates the conversion error for a bonded validator.
    pub fn consensus(&self, tokens: &Int, bonded: bool) -> Result<i64> {
        if bonded {
            self.potential(tokens)
        } else {
            Ok(0)
        }
    }

    /// Convert voting power back into base token units.
    ///
    /// # Errors
    /// Returns an arithmetic error when the product exceeds the SDK limit.
    pub fn tokens(&self, power: i64) -> Result<Int> {
        Int::from_i64(power).checked_mul(&self.units)
    }
}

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

    /// Whether `Keeper.Unbond` must jail the operator for falling below
    /// the minimum self-delegation. Supply the remaining delegation shares
    /// and the validator's exchange rate *before* those shares are removed.
    ///
    /// Go rounds the decimal result first and then drops fractional tokens.
    /// Both addresses are decoded SDK address bytes.
    ///
    /// # Errors
    ///
    /// Returns the token conversion error for an active operator's own stake.
    pub fn should_jail_after_unbond(
        self,
        delegator: &[u8],
        operator: &[u8],
        jailed: bool,
        remaining: &LegacyDec,
        minimum: &Int,
    ) -> Result<bool> {
        if jailed || delegator != operator {
            return Ok(false);
        }
        Ok(self.tokens_from_shares(remaining)?.truncate_int() < *minimum)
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

/// Shares issued by a delegation and both updated validator balances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issuance {
    /// New shares to add to the delegator's position.
    pub issued: LegacyDec,
    /// Backing tokens after the deposit.
    pub tokens: Int,
    /// Total shares after the deposit.
    pub shares: LegacyDec,
}

/// Result of removing shares from a validator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redemption {
    /// Whole tokens returned to the delegator or moved to the next validator.
    pub payout: Int,
    /// Tokens remaining on the validator.
    pub tokens: Int,
    /// Shares remaining on the validator.
    pub shares: LegacyDec,
}

/// Failures distinguished by the staking keeper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExchangeError {
    /// The validator has no tokens to convert into shares.
    NoBacking,
    /// Even the truncated share request exceeds the delegation.
    ExceedsDelegation,
    /// Removing the calculated payout would make the validator balance negative.
    ExceedsValidator,
    /// SDK arithmetic failed before the next keeper check.
    Arithmetic(cosmos_sdk_math::MathError),
}

/// The original name for the errors returned by share redemption.
pub use ExchangeError as RedemptionError;

impl From<cosmos_sdk_math::MathError> for ExchangeError {
    fn from(value: cosmos_sdk_math::MathError) -> Self {
        Self::Arithmetic(value)
    }
}

impl std::fmt::Display for ExchangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoBacking => f.write_str("insufficient delegation shares"),
            Self::ExceedsDelegation => f.write_str("invalid shares amount"),
            Self::ExceedsValidator => {
                f.write_str("attempting to remove more tokens than available in validator")
            }
            Self::Arithmetic(error) => f.write_str(&error.panic_message()),
        }
    }
}

impl std::error::Error for ExchangeError {}

impl ExchangeRate<'_> {
    /// Like `AddTokensFromDel`, price the deposit at the original
    /// exchange rate, then add tokens and shares in keeper order. The
    /// caller validates the deposit and applies all changes together.
    ///
    /// # Errors
    /// Returns `NoBacking` for an existing supply without tokens. If any
    /// arithmetic fails, no partially updated validator is returned.
    pub fn add_tokens_from_delegation(
        self,
        amount: &Int,
    ) -> std::result::Result<Issuance, ExchangeError> {
        if self.tokens.is_zero() && !self.shares.is_zero() {
            return Err(ExchangeError::NoBacking);
        }
        let issued = self.issued(amount)?;
        let tokens = self.tokens.checked_add(amount)?;
        let shares = self.shares.checked_add(&issued)?;
        Ok(Issuance {
            issued,
            tokens,
            shares,
        })
    }

    /// `ValidateUnbondAmount`. Keep both SDK divisions and the order of
    /// their range checks. An accepted request is capped at the shares
    /// actually held by the delegator.
    ///
    /// # Errors
    /// Reports missing backing, arithmetic failure or insufficient shares.
    pub fn unbond_shares(
        self,
        amount: &Int,
        held: &LegacyDec,
    ) -> std::result::Result<LegacyDec, ExchangeError> {
        if self.tokens.is_zero() {
            return Err(ExchangeError::NoBacking);
        }
        let requested = self.shares_from_tokens(amount)?;
        if self.shares_from_tokens_truncated(amount)? > *held {
            return Err(ExchangeError::ExceedsDelegation);
        }
        Ok(requested.min(held.clone()))
    }

    /// `RemoveDelShares`. The caller supplies the approved, nonnegative
    /// shares. A partial redemption leaves rounding dust on the validator.
    /// The last delegation receives the entire remaining balance.
    ///
    /// # Errors
    /// Reports arithmetic failure or a negative resulting token balance.
    pub fn remove_shares(
        self,
        redeemed: &LegacyDec,
    ) -> std::result::Result<Redemption, ExchangeError> {
        let shares = self.shares.checked_sub(redeemed)?;
        if shares.is_zero() {
            return Ok(Redemption {
                payout: self.tokens.clone(),
                tokens: Int::zero(),
                shares,
            });
        }
        let payout = self.tokens_from_shares(redeemed)?.truncate_int();
        let tokens = self.tokens.checked_sub(&payout)?;
        if tokens.is_negative() {
            return Err(ExchangeError::ExceedsValidator);
        }
        Ok(Redemption {
            payout,
            tokens,
            shares,
        })
    }
}
