//! Integer spend limits and the Cosmos SDK bank send authorization.

use cosmos_sdk_math::{Int, MathError};
use std::fmt;

/// Failure in the SDK's sorted coin arithmetic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpendError {
    /// The stored spend limit has denominations out of order.
    LimitOrder,
    /// The transfer has denominations out of order.
    PaymentOrder,
    /// A sum or difference exceeded the SDK integer range.
    Arithmetic(MathError),
}

impl fmt::Display for SpendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LimitOrder => f.write_str("Coins (self) must be sorted"),
            Self::PaymentOrder => f.write_str("Wrong argument: coins must be sorted"),
            Self::Arithmetic(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for SpendError {}

/// Result of a bank grant's `SendAuthorization.Accept`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendDecision<'a> {
    /// At least one denomination exceeds its allowance.
    Exceeded,
    /// The allow list excludes the recipient.
    Denied,
    /// Spend accepted. Remove the exhausted grant and its expiry entry.
    Delete,
    /// Spend accepted. Replace the limit and retain the allow list and expiry.
    Update(Vec<(&'a str, Int)>),
}

/// Sorted, nonzero differences in denomination order. Negative amounts
/// are retained for callers of `Coins.SafeSub` that inspect the result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemainingLimit<'a>(Vec<(&'a str, Int)>);

impl<'a> RemainingLimit<'a> {
    /// Subtract an already normalized payment from a stored limit.
    /// Applications implement `NewCoins` and denomination validation.
    /// The keeper can encounter duplicate denominations in an existing grant.
    ///
    /// # Errors
    /// Both inputs are checked for order before any arithmetic. Add all
    /// stored amounts for a denomination before subtracting any payment.
    pub fn subtract(
        limit: impl Iterator<Item = (&'a str, &'a Int)> + Clone,
        payment: impl Iterator<Item = (&'a str, &'a Int)> + Clone,
    ) -> Result<Self, SpendError> {
        use crate::integer::{self, AddError};

        let coins = integer::subtract(limit, payment, |denom, value| (denom, value)).map_err(
            |e| match e {
                AddError::ReceiverOrder => SpendError::LimitOrder,
                AddError::ArgumentOrder => SpendError::PaymentOrder,
                AddError::Arithmetic(error) => SpendError::Arithmetic(error),
            },
        )?;
        Ok(Self(coins))
    }

    /// Whether the payment exceeded the limit for any denomination.
    #[must_use]
    pub fn exceeded(&self) -> bool {
        self.0.iter().any(|(_, amount)| amount.is_negative())
    }

    /// Take the full arithmetic result, including any negative amounts.
    #[must_use]
    pub fn into_coins(self) -> Vec<(&'a str, Int)> {
        self.0
    }

    /// Apply the bank recipient list after checking the remaining funds.
    /// A nonempty list charges ten gas before each comparison, including
    /// the first match. An empty list permits any recipient.
    ///
    /// # Errors
    /// Returns the first gas meter error before granting permission.
    pub fn authorize<E>(
        self,
        recipient: &str,
        allowed: &[String],
        mut charge: impl FnMut(u64) -> Result<(), E>,
    ) -> Result<SendDecision<'a>, E> {
        if self.exceeded() {
            return Ok(SendDecision::Exceeded);
        }
        let mut found = allowed.is_empty();
        for entry in allowed {
            charge(crate::LIST_GAS_PER_ITERATION)?;
            if entry == recipient {
                found = true;
                break;
            }
        }
        if !found {
            return Ok(SendDecision::Denied);
        }
        if self.0.is_empty() {
            return Ok(SendDecision::Delete);
        }
        Ok(SendDecision::Update(self.0))
    }
}
