//! Scheduling a redelegation after the source shares have been removed.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Result of looking up the source validator again after Unbond.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RedelegationSource<T> {
    /// Unbond removed the last shares of an unbonded validator.
    Removed,
    /// A validator still in the active set.
    Bonded,
    /// The validator is already leaving the set.
    Unbonding {
        /// Existing completion time.
        time: T,
        /// Height at which the validator began unbonding.
        height: i64,
    },
    /// Inactive validator with remaining shares.
    Unbonded,
    /// Invalid validator status.
    UnknownStatus,
}

/// Outcome of the SDK staking keeper's `getBeginInfo`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RedelegationTiming<T> {
    /// Create a redelegation entry and its queue record.
    Queue {
        /// Time at which the redelegation can be completed.
        time: T,
        /// Entry creation height.
        height: i64,
    },
    /// Return Go's zero time without creating an entry.
    Immediate,
    /// Return the SDK's missing-validator error.
    MissingValidator,
    /// Map an invalid status to the SDK panic.
    UnknownStatus,
}

/// Preserve the metered duration read even for an existing validator
/// that does not need a new deadline. SDK v0.46 reads it lazily.
/// The application provides its own time addition and block height.
///
/// # Errors
///
/// Propagates a failed duration read on the branches that load it.
pub fn redelegation_timing<T, D, E>(
    version: SdkVersion,
    source: RedelegationSource<T>,
    read_duration: impl FnOnce() -> Result<D, E>,
    new_deadline: impl FnOnce(D) -> (T, i64),
) -> Result<RedelegationTiming<T>, E> {
    use RedelegationSource as Source;
    use RedelegationTiming as Timing;

    let existing = match source {
        Source::Removed => match version {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => None,
            SdkVersion::UpstreamV0_53_9 => return Ok(Timing::Immediate),
            SdkVersion::Celestia(_) | SdkVersion::OsmosisV0_50_14V30 => {
                return Ok(Timing::MissingValidator);
            }
        },
        Source::Bonded => None,
        Source::Unbonding { time, height } => Some(Timing::Queue { time, height }),
        Source::Unbonded => Some(Timing::Immediate),
        Source::UnknownStatus => Some(Timing::UnknownStatus),
    };
    if let Some(timing) = existing {
        if version != SdkVersion::Celestia(CelestiaSdk::V0_46) {
            read_duration()?;
        }
        return Ok(timing);
    }
    let (time, height) = new_deadline(read_duration()?);
    Ok(Timing::Queue { time, height })
}
