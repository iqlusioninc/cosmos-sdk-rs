//! Governance deadline handling. Deposits are settled before proposal
//! messages execute. A message failure rolls back only the message cache.

use super::Decision;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Operation on all recorded deposits for a proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepositDisposition {
    /// Return each deposit to its owner, then clear the records.
    Refund,
    /// Destroy the deposited coins and clear the records.
    Burn,
    /// Keep funds in escrow for the regular voting period.
    Retain,
}

impl DepositDisposition {
    /// A proposal failed to reach the minimum deposit by its deadline.
    /// SDK v0.46 predates the configurable burn policy.
    #[must_use]
    pub const fn inactive(sdk: SdkVersion, burn_prevote: bool) -> Self {
        if burn_prevote && !matches!(sdk, SdkVersion::Celestia(CelestiaSdk::V0_46)) {
            Self::Burn
        } else {
            Self::Refund
        }
    }
}

/// What the keeper does after removing the current voting deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VotingOutcome {
    /// Run all messages in a cache and commit only if every one succeeds.
    Execute,
    /// Finish voting and record a rejected proposal.
    Reject,
    /// Clear the expedited flag and schedule a regular deadline measured
    /// from the original voting start, retaining the first tally.
    Extend,
}

/// Actions for a completed tally. The host writes the result in its own
/// protobuf schema and supplies the corresponding bank and router calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settlement {
    /// Deposit operation before processing the outcome.
    pub deposits: DepositDisposition,
    /// Next step for the proposal.
    pub outcome: VotingOutcome,
}

impl Decision {
    /// An unsuccessful expedited proposal converts to regular voting even
    /// when its first tally would otherwise burn the deposits.
    #[must_use]
    pub const fn settle(self, sdk: SdkVersion, expedited: bool) -> Settlement {
        let legacy = matches!(sdk, SdkVersion::Celestia(CelestiaSdk::V0_46));
        if expedited && !legacy && !self.passes {
            return Settlement {
                deposits: DepositDisposition::Retain,
                outcome: VotingOutcome::Extend,
            };
        }
        Settlement {
            deposits: if self.burn_deposits {
                DepositDisposition::Burn
            } else {
                DepositDisposition::Refund
            },
            outcome: if self.passes {
                VotingOutcome::Execute
            } else {
                VotingOutcome::Reject
            },
        }
    }
}
