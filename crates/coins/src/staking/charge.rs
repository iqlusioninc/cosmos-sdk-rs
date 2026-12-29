//! Staking keeper order for one infraction. The application supplies a
//! block cache and a keeper bound to the validator at the start of Slash.

use cosmos_sdk_math::{Int, LegacyDec, MathError};
use cosmos_sdk_version::SdkVersion;

use super::{PowerReduction, validator_slash};

/// One validator's staking, distribution and bank operations. Return
/// records in keeper iteration order, with the application's scan limits.
/// Both slash callbacks return the assessed amount, which may be greater
/// than the balance still available to burn.
pub trait SlashKeeper {
    /// Application error, including failures reading proven state.
    type Error;
    /// One unbonding delegation or its primary key.
    type Unbonding;
    /// One outgoing redelegation or its primary key.
    type Redelegation;

    /// Run the modification hook before comparing heights.
    ///
    /// # Errors
    /// Return only failures the executing release propagates.
    fn before_modified(&mut self) -> Result<(), Self::Error>;
    /// Collect unbonding delegations under the validator index.
    ///
    /// # Errors
    /// Propagate index and record errors.
    fn unbondings(&mut self) -> Result<Vec<Self::Unbonding>, Self::Error>;
    /// Charge all eligible entries in one withdrawal.
    ///
    /// # Errors
    /// Propagate failed assessments, writes and pool burns.
    fn slash_unbonding(
        &mut self,
        record: Self::Unbonding,
        height: i64,
        factor: &LegacyDec,
    ) -> Result<Int, Self::Error>;
    /// Collect outgoing redelegations after the withdrawal writes.
    ///
    /// # Errors
    /// Propagate index and record errors.
    fn redelegations(&mut self) -> Result<Vec<Self::Redelegation>, Self::Error>;
    /// Charge all eligible entries in one redelegation.
    ///
    /// # Errors
    /// Propagate failed assessments, destination unbonds and pool burns.
    fn slash_redelegation(
        &mut self,
        record: Self::Redelegation,
        height: i64,
        factor: &LegacyDec,
    ) -> Result<Int, Self::Error>;
    /// Close the distribution period before reducing validator tokens.
    ///
    /// # Errors
    /// Return only failures the executing release propagates.
    fn before_slashed(&mut self, fraction: &LegacyDec) -> Result<(), Self::Error>;
    /// Rewrite the validator and burn tokens from its staking pool.
    ///
    /// # Errors
    /// Propagate validator and bank errors.
    fn remove_and_burn(self, tokens: &Int) -> Result<(), Self::Error>;
}

/// A failed staking slash. The caller discards all staged changes.
#[derive(Debug)]
pub enum SlashError<E> {
    /// The infraction lies after the current block.
    FutureHeight,
    /// A checked SDK arithmetic operation failed.
    Arithmetic(MathError),
    /// The application could not complete a keeper operation.
    Keeper(E),
}

/// The initial token charge, computed before looking up the validator.
#[derive(Debug)]
pub struct SlashCharge<'a> {
    sdk: SdkVersion,
    height: i64,
    factor: &'a LegacyDec,
    remaining: Int,
}

impl<'a> SlashCharge<'a> {
    /// Pass the infraction height used by staking, after any consensus
    /// delay. Reject negative factors first using the release's error.
    ///
    /// # Errors
    /// Returns the first SDK power conversion or multiplication error.
    pub fn new(
        sdk: SdkVersion,
        reduction: &PowerReduction,
        height: i64,
        power: i64,
        factor: &'a LegacyDec,
    ) -> Result<Self, MathError> {
        Ok(Self {
            sdk,
            height,
            factor,
            remaining: reduction.slash_target(power, factor)?,
        })
    }

    /// Apply to a bonded or unbonding validator. Supply its token balance
    /// before this charge. Every historical record must be visited even
    /// when previous assessments have already consumed the target.
    ///
    /// # Errors
    /// Stops at the first propagated keeper or arithmetic error, or at a
    /// future infraction height. Never commit the cache on failure.
    pub fn execute<K: SlashKeeper>(
        mut self,
        block_height: i64,
        tokens: &Int,
        mut keeper: K,
    ) -> Result<Int, SlashError<K::Error>> {
        keeper.before_modified().map_err(SlashError::Keeper)?;
        if self.height > block_height {
            return Err(SlashError::FutureHeight);
        }
        if self.height < block_height {
            for record in keeper.unbondings().map_err(SlashError::Keeper)? {
                let assessed = keeper
                    .slash_unbonding(record, self.height, self.factor)
                    .map_err(SlashError::Keeper)?;
                self.account(&assessed).map_err(SlashError::Arithmetic)?;
            }
            for record in keeper.redelegations().map_err(SlashError::Keeper)? {
                let assessed = keeper
                    .slash_redelegation(record, self.height, self.factor)
                    .map_err(SlashError::Keeper)?;
                self.account(&assessed).map_err(SlashError::Arithmetic)?;
            }
        }
        let Some(charge) =
            validator_slash(self.sdk, self.remaining, tokens).map_err(SlashError::Arithmetic)?
        else {
            return Ok(Int::zero());
        };
        if let Some(fraction) = charge.fraction {
            keeper
                .before_slashed(&fraction)
                .map_err(SlashError::Keeper)?;
        }
        keeper
            .remove_and_burn(&charge.burn)
            .map_err(SlashError::Keeper)?;
        Ok(charge.burn)
    }

    fn account(&mut self, assessed: &Int) -> Result<(), MathError> {
        if !assessed.is_zero() {
            self.remaining = self.remaining.checked_sub(assessed)?;
        }
        Ok(())
    }
}
