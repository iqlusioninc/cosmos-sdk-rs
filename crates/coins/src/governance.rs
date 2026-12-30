//! Governance ballot validation for the v1 message server and the legacy
//! SDK's `ValidateBasic`. The application handles address decoding,
//! metadata limits, proposal status, events and hooks.

mod cancel;
pub use cancel::{
    CancelError, CancellationPayment, ChargeDestination, cancellation_payment, check_cancellation,
};

mod deadlines;
pub use deadlines::{DepositDisposition, Settlement, VotingOutcome};

mod deposit;
pub use deposit::{DepositRule, deposit_denoms_allowed, deposit_shortfall, is_all_gte};

mod tally;
pub use tally::{
    CountError, Decision, Tally, TallyParams, ValidatorPower, VoteCounter, defer_vote_removal,
};

use cosmos_sdk_math::LegacyDec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// A single choice becomes a weighted vote with the SDK's decimal spelling.
pub const SINGLE_WEIGHT: &str = "1.000000000000000000";

/// Failure before the keeper looks up the proposal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VoteError {
    /// No options. The caller renders its nil or empty list as appropriate.
    Empty,
    /// Index of the first unrecognized choice or malformed weight.
    Invalid(usize),
    /// A valid option recurs.
    Duplicate,
    /// Total weight is smaller than one.
    BelowOne,
    /// Total weight is larger than one.
    AboveOne,
}

impl VoteError {
    /// SDK diagnostic for a duplicate or an incorrect total. Empty and
    /// invalid ballots use the application's type-specific formatter.
    #[must_use]
    pub const fn detail(self, sdk: SdkVersion) -> Option<&'static str> {
        let legacy = matches!(sdk, SdkVersion::Celestia(CelestiaSdk::V0_46));
        match (self, legacy) {
            (Self::Empty | Self::Invalid(_), _) => None,
            (Self::Duplicate, true) => Some("Duplicated vote option"),
            (Self::Duplicate, false) => Some("duplicated vote option"),
            (Self::BelowOne, true) => Some("Total weight lower than 1.00"),
            (Self::BelowOne, false) => Some("total weight lower than 1.00"),
            (Self::AboveOne, true) => Some("Total weight overflow 1.00"),
            (Self::AboveOne, false) => Some("total weight overflow 1.00"),
        }
    }
}

/// The four defined choices are yes, abstain, no and no with veto.
#[must_use]
pub const fn valid_option(choice: i32) -> bool {
    matches!(choice, 1..=4)
}

fn weight(choice: i32, value: &str) -> Option<LegacyDec> {
    if !valid_option(choice) {
        return None;
    }
    LegacyDec::from_str_go(value)
        .ok()
        .filter(|w| w.is_positive() && *w <= LegacyDec::one())
}

/// The individual option check made by `AddVote`, including callers
/// outside the weighted message server.
#[must_use]
pub fn valid_weighted_option(choice: i32, value: &str) -> bool {
    weight(choice, value).is_some()
}

/// Check a weighted vote in wire order, parsing each weight once. Keep
/// the original strings when encoding an accepted vote. For example, the
/// SDK preserves both decimal places in `"0.50"`.
///
/// # Errors
/// An invalid option wins over a duplicate at the same position. The SDK
/// checks the total only after all options were valid and distinct.
pub fn validate_weighted<'a>(
    options: impl IntoIterator<Item = (i32, &'a str)>,
) -> Result<(), VoteError> {
    let mut seen = 0_u8;
    let mut total = LegacyDec::zero();
    for (index, (choice, value)) in options.into_iter().enumerate() {
        let amount = weight(choice, value).ok_or(VoteError::Invalid(index))?;
        let bit = 1_u8 << choice;
        if seen & bit != 0 {
            return Err(VoteError::Duplicate);
        }
        seen |= bit;
        // At most four distinct options can reach this addition. Each is
        // bounded by one, well within the SDK decimal range.
        total = total
            .checked_add(&amount)
            .map_err(|_| VoteError::AboveOne)?;
    }
    if seen == 0 {
        return Err(VoteError::Empty);
    }
    match total.cmp(&LegacyDec::one()) {
        core::cmp::Ordering::Less => Err(VoteError::BelowOne),
        core::cmp::Ordering::Greater => Err(VoteError::AboveOne),
        core::cmp::Ordering::Equal => Ok(()),
    }
}
