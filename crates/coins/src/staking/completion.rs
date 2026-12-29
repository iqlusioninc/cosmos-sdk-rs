//! Unbonding validator transitions in the staking end blocker.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// How the keeper removes addresses from a mature validator queue entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidatorQueue {
    /// v0.46 deletes the entire time and height entry after processing it.
    WholeBatch,
    /// Each completed validator leaves the queue separately. Held ones stay.
    PerAddress,
}

/// A validator ready to transition from unbonding to unbonded.
#[derive(Clone, Copy, Debug)]
pub struct ValidatorCompletion<'a> {
    indexes: &'a [u64],
    queue: ValidatorQueue,
}

/// Staking operations in keeper order for a single validator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidatorStep {
    /// Remove the ID's lookup index, retaining its type record.
    DeleteIndex(u64),
    /// Save the new status with the original unbonding IDs still present.
    StoreUnbonded,
    /// Run the keeper's validator removal and hooks when no shares remain.
    RemoveValidator,
    /// Remove this address from its time and height entry.
    Dequeue,
}

impl ValidatorQueue {
    /// Select the validator completion rules of the executing SDK.
    #[must_use]
    pub const fn for_sdk(sdk: SdkVersion) -> Self {
        match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => Self::WholeBatch,
            SdkVersion::Celestia(_)
            | SdkVersion::OsmosisV0_50_14V30
            | SdkVersion::UpstreamV0_53_9 => Self::PerAddress,
        }
    }

    /// Call after checking the deadline, height and unbonding status.
    /// A held validator stays queued without any writes. The legacy wire
    /// type has neither holds nor ID indexes.
    #[must_use]
    pub fn completion(self, holds: i64, ids: &[u64]) -> Option<ValidatorCompletion<'_>> {
        let indexes = match self {
            Self::WholeBatch => &[][..],
            Self::PerAddress if holds != 0 => return None,
            Self::PerAddress => ids,
        };
        Some(ValidatorCompletion {
            indexes,
            queue: self,
        })
    }
}

impl<'a> ValidatorCompletion<'a> {
    /// Yield the keeper operations without cloning the ID list. Stop on
    /// the first error. For `WholeBatch`, delete the original queue key
    /// only after processing all its validators successfully.
    pub fn steps(self, zero_shares: bool) -> impl Iterator<Item = ValidatorStep> + 'a {
        self.indexes
            .iter()
            .copied()
            .map(ValidatorStep::DeleteIndex)
            .chain([ValidatorStep::StoreUnbonded])
            .chain(zero_shares.then_some(ValidatorStep::RemoveValidator))
            .chain((self.queue == ValidatorQueue::PerAddress).then_some(ValidatorStep::Dequeue))
    }
}
