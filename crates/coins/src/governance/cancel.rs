//! Proposal cancellation for SDK releases with `MsgCancelProposal`.
//! The message server parses the signer before loading the proposal.

use cosmos_sdk_math::{Int, LegacyDec};
use std::fmt;

/// The first failed check in the proposal keeper.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum CancelError {
    /// Proposals persisted by an older SDK may have no proposer.
    MissingProposer,
    /// Only the original proposer can cancel.
    WrongProposer,
    /// The proposal has left both the deposit and voting periods.
    Inactive,
    /// The voting deadline has passed but the end blocker has yet to run.
    VotingEnded,
}

impl CancelError {
    /// x/gov ABCI code.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::WrongProposer => 18,
            Self::VotingEnded => 20,
            Self::MissingProposer | Self::Inactive => 21,
        }
    }

    /// Keeper context, before the SDK appends its registered error.
    #[must_use]
    pub fn detail(self, id: u64, signer: &str) -> String {
        match self {
            Self::MissingProposer => {
                format!("proposal {id} doesn't have proposer {signer}, so cannot be canceled")
            }
            Self::WrongProposer => format!("invalid proposer {signer}"),
            Self::Inactive => "proposal should be in the deposit or voting period".into(),
            Self::VotingEnded => format!("voting period is already ended for this proposal {id}"),
        }
    }
}

impl fmt::Display for CancelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongProposer => "invalid proposer",
            Self::VotingEnded => "voting period already ended",
            Self::MissingProposer | Self::Inactive => "invalid proposal",
        })
    }
}
impl std::error::Error for CancelError {}

/// Check the stored proposer, v1 proposal status and voting deadline.
/// Pass normalized (seconds, nanoseconds) pairs. Equality at the voting
/// deadline is allowed. The deposit deadline is never checked here.
///
/// # Errors
/// Returns the first rejection in Go keeper order.
pub fn check_cancellation(
    proposer: &str,
    signer: &str,
    status: i32,
    voting_end: Option<(i64, i32)>,
    now: (i64, i32),
) -> Result<(), CancelError> {
    const DEPOSIT_PERIOD: i32 = 1;
    const VOTING_PERIOD: i32 = 2;
    if proposer.is_empty() {
        return Err(CancelError::MissingProposer);
    }
    if proposer != signer {
        return Err(CancelError::WrongProposer);
    }
    if !matches!(status, DEPOSIT_PERIOD | VOTING_PERIOD) {
        return Err(CancelError::Inactive);
    }
    if voting_end.is_some_and(|end| end < now) {
        return Err(CancelError::VotingEnded);
    }
    Ok(())
}

/// Split of one deposited coin, before totaling charges across owners.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CancellationPayment {
    /// Return the difference to this depositor.
    pub refund: Int,
    /// Accumulate this amount for a single transfer after all refunds.
    pub charge: Int,
}

/// Apply the configured ratio to one depositor and denomination. Truncate
/// the charge first so the depositor keeps the whole rounding remainder.
///
/// # Errors
/// Propagates SDK decimal multiplication or integer subtraction overflow.
pub fn cancellation_payment(
    amount: &Int,
    rate: &LegacyDec,
) -> cosmos_sdk_math::Result<CancellationPayment> {
    let charge = amount.to_legacy_dec().checked_mul(rate)?.truncate_int();
    let refund = amount.checked_sub(&charge)?;
    Ok(CancellationPayment { refund, charge })
}

/// The keeper routes the total only if at least one charge is nonzero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeDestination<'a> {
    /// Burn from the governance account.
    Burn,
    /// Call the distribution keeper, which also updates its fee pool.
    CommunityPool,
    /// Decode this address and send the charges to its account.
    Account(&'a str),
}

impl<'a> ChargeDestination<'a> {
    /// Compare with the distribution module's canonical address string
    /// before asking the host to decode an arbitrary recipient.
    #[must_use]
    pub fn resolve(destination: &'a str, distribution: &str) -> Self {
        if destination.is_empty() {
            Self::Burn
        } else if destination == distribution {
            Self::CommunityPool
        } else {
            Self::Account(destination)
        }
    }
}
