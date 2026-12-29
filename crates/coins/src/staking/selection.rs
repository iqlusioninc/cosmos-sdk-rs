//! End-of-block changes after the keeper ranks validators by voting power.
//! The application owns status transitions and hooks. A validator moving
//! between pools contributes all its tokens, including sub-power amounts.

use super::{BondStatus, LastPower, PowerReduction, PowerUpdates};
use cosmos_sdk_math::{Int, MathError};
use cosmos_sdk_version::SdkVersion;
use std::{cmp::Ordering, collections::BTreeMap};

/// What to do with a validator read from the reverse power index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankDecision {
    /// End the scan at zero voting power.
    Stop,
    /// Keep a bonded validator at this power.
    Retain(i64),
    /// Bond the validator and run the keeper hooks before selecting it.
    Bond(i64),
}

/// Failure during the staking keeper's power-index scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RankError {
    /// The executing Go SDK panics on this invalid record.
    Panic(&'static str),
    /// The executing Go SDK returns this error to its caller.
    Keeper(&'static str),
    /// Token conversion failed before the keeper checked the status.
    Power(MathError),
}

impl std::fmt::Display for RankError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Panic(detail) | Self::Keeper(detail) => f.write_str(detail),
            Self::Power(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for RankError {}

impl PowerReduction {
    /// Apply the keeper checks in order to one ranked record, after
    /// checking the validator limit. A new bond contributes all its tokens
    /// to [`ValidatorSelection::select`], including sub-power amounts.
    ///
    /// # Errors
    /// Reports a jailed validator even at zero power. A malformed status
    /// only matters for nonzero power. The error distinguishes the legacy
    /// panic path from a returned keeper error without unwinding in Rust.
    pub fn ranked(
        &self,
        sdk: SdkVersion,
        tokens: &Int,
        status: BondStatus,
        jailed: bool,
    ) -> Result<RankDecision, RankError> {
        let invalid = |detail| match sdk {
            SdkVersion::Celestia(_) | SdkVersion::OsmosisV0_50_14V30 => RankError::Panic(detail),
            SdkVersion::UpstreamV0_53_9 => RankError::Keeper(detail),
        };
        if jailed {
            return Err(invalid(
                "should never retrieve a jailed validator from the power store",
            ));
        }
        let power = self.potential(tokens).map_err(RankError::Power)?;
        if power == 0 {
            return Ok(RankDecision::Stop);
        }
        match status {
            BondStatus::Bonded => Ok(RankDecision::Retain(power)),
            BondStatus::Unbonded | BondStatus::Unbonding => Ok(RankDecision::Bond(power)),
            BondStatus::Unspecified => Err(invalid("unexpected validator status")),
        }
    }
}

/// The only bank transfer needed after updating the active set.
#[derive(Debug, PartialEq, Eq)]
pub enum PoolTransfer {
    /// Send this amount to the bonded pool from the not-bonded pool.
    Bond(Int),
    /// Return this amount from the bonded pool to the not-bonded pool.
    Unbond(Int),
}

/// Final writes after all changes, in keeper order.
#[derive(Debug, PartialEq, Eq)]
pub struct ValidatorChanges {
    entering: Int,
    leaving: Int,
    /// Replace last total power after the transfer if any update was emitted.
    pub total_power: Option<Int>,
}

/// A single pass over the keeper's selected validators. Construct with
/// last powers keyed by raw operator address, using [`LastPower::from_store`]
/// for the executing SDK. Only last powers need to be retained.
#[derive(Debug)]
pub struct ValidatorSelection {
    remaining: BTreeMap<Vec<u8>, LastPower>,
    powers: PowerUpdates,
    entering: Int,
}

impl ValidatorSelection {
    /// Consume the previous set without copying its addresses or power values.
    #[must_use]
    pub fn new(previous: BTreeMap<Vec<u8>, LastPower>) -> Self {
        Self {
            remaining: previous,
            powers: PowerUpdates::default(),
            entering: Int::zero(),
        }
    }

    /// Process each selected operator in descending power-index order, up to
    /// the validator limit or the first zero power. For a new bond pass the
    /// post-hook token amount, even if the power itself did not change.
    /// A returned record requires a corresponding validator update.
    ///
    /// # Errors
    /// Returns arithmetic errors before any later operator is processed.
    pub fn select(
        &mut self,
        operator: &[u8],
        power: i64,
        new_bond: Option<&Int>,
    ) -> Result<Option<Vec<u8>>, MathError> {
        if let Some(tokens) = new_bond {
            self.entering = self.entering.checked_add(tokens)?;
        }
        let previous = self.remaining.remove(operator);
        self.powers.select(previous.as_ref(), power)
    }

    /// Return the former validators in raw address order and the pending
    /// changes. For each operator start unbonding, call
    /// [`ValidatorChanges::unbond`], then delete its last power and emit
    /// the zero-power update. This ordering allows keeper hooks to fail
    /// without touching later operators.
    pub fn removals(mut self) -> (impl ExactSizeIterator<Item = Vec<u8>>, ValidatorChanges) {
        if !self.remaining.is_empty() {
            self.powers.removed();
        }
        (
            self.remaining.into_keys(),
            ValidatorChanges {
                entering: self.entering,
                leaving: Int::zero(),
                total_power: self.powers.finish(),
            },
        )
    }
}

impl ValidatorChanges {
    /// Record the post-hook token balance of one departing validator.
    ///
    /// # Errors
    /// Returns a math error on overflow before deleting its power record.
    pub fn unbond(&mut self, tokens: &Int) -> Result<(), MathError> {
        self.leaving = self.leaving.checked_add(tokens)?;
        Ok(())
    }

    /// Net the full token balances after all removals. Skip the bank call
    /// entirely when the totals are equal.
    ///
    /// # Errors
    /// Returns a math error if the net amount exceeds the SDK limit.
    pub fn transfer(&self) -> Result<Option<PoolTransfer>, MathError> {
        Ok(match self.entering.cmp(&self.leaving) {
            Ordering::Equal => None,
            Ordering::Greater => Some(PoolTransfer::Bond(
                self.entering.checked_sub(&self.leaving)?,
            )),
            Ordering::Less => Some(PoolTransfer::Unbond(
                self.leaving.checked_sub(&self.entering)?,
            )),
        })
    }
}
