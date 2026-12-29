//! Keep voter rewards in commit order, including zero rewards.

use core::fmt;
use cosmos_sdk_math::MathError;

use super::Allocation;
use crate::{DecCoin, safe_sub};

/// Failure while allocating a commit's voter rewards.
#[derive(Debug, PartialEq, Eq)]
pub enum AllocationError<E> {
    /// Looking up or crediting a validator failed.
    Keeper(E),
    /// A share or product failed.
    Math(MathError),
    /// Subtracting the credited reward failed.
    Subtraction(MathError),
    /// A credited amount exceeds the fees left in the pool.
    NegativeAmount,
}

impl<E: fmt::Display> fmt::Display for AllocationError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Keeper(error) => error.fmt(f),
            Self::Math(error) | Self::Subtraction(error) => error.fmt(f),
            Self::NegativeAmount => f.write_str("negative coin amount"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for AllocationError<E> {}

impl Allocation {
    /// Apply voter rewards and return the exact remainder for the community
    /// pool. Supply all voters in commit order, including absent votes.
    /// Start with the collected fees less any proposer reward actually paid.
    ///
    /// Use a vector or a transparent coin collection that preserves the
    /// denominations, amounts and order of the vector it wraps.
    /// The lookup, calculation, credit and subtraction occur in this order
    /// for each voter. Store charges and events stay with the caller.
    ///
    /// # Errors
    /// Stops at the first keeper error, arithmetic failure or negative
    /// remainder. Callers must discard partial writes on failure.
    pub fn distribute<'a, S: ?Sized, V, E, R: From<Vec<DecCoin>> + AsRef<[DecCoin]>>(
        &self,
        state: &mut S,
        mut remaining: R,
        votes: impl IntoIterator<Item = (&'a [u8], i64)>,
        mut lookup: impl FnMut(&mut S, &[u8]) -> Result<V, E>,
        mut credit: impl FnMut(&mut S, V, &R) -> Result<(), E>,
    ) -> Result<R, AllocationError<E>> {
        for (address, power) in votes {
            let validator = lookup(state, address).map_err(AllocationError::Keeper)?;
            let reward = R::from(self.reward(power).map_err(AllocationError::Math)?);
            credit(state, validator, &reward).map_err(AllocationError::Keeper)?;
            let (next, negative) = safe_sub(remaining.as_ref(), reward.as_ref())
                .map_err(AllocationError::Subtraction)?;
            if negative {
                return Err(AllocationError::NegativeAmount);
            }
            remaining = R::from(next);
        }
        Ok(remaining)
    }
}
