//! Eligibility before a redelegation and scheduling after removing the source shares.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Keeper errors returned before removing any source shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedelegationError {
    /// Both operators identify the same validator.
    SameValidator,
    /// The destination is absent. SDK v0.46 also uses this for an absent source.
    MissingDestination,
    /// SDK v0.50 and later distinguish an absent source.
    MissingSource,
    /// The delegator already has an incoming redelegation to the source.
    Transitive,
    /// The record for this delegator and validator pair is full.
    TooManyEntries,
}

impl RedelegationError {
    /// ABCI code in the staking codespace.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::SameValidator => 29,
            Self::MissingDestination => 31,
            Self::MissingSource => 44,
            Self::Transitive => 32,
            Self::TooManyEntries => 33,
        }
    }
}

/// Result of the checks before `BeginRedelegation` calls `Unbond`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RedelegationCheck<V, R> {
    /// Validated state, in transfer order.
    Allowed {
        /// Source validator before shares are removed.
        source: V,
        /// Destination validator before shares are issued.
        destination: V,
        /// Previous redelegation for this owner and pair, if any.
        existing: Option<R>,
    },
    /// Stop before changing either position.
    Rejected(RedelegationError),
}

/// Check a pair in source-to-destination order, preserving the Go keeper's
/// destination-first lookups. The caller binds the delegator and any
/// required keys to its callbacks. The record callback supplies the record
/// and its entry count. Only an existing record incurs a limit read.
///
/// # Errors
///
/// Propagates the first storage error without invoking later callbacks.
pub fn check_redelegation<C, A: Copy + Eq, V, R, E>(
    version: SdkVersion,
    state: &mut C,
    [src, dst]: [A; 2],
    mut validator: impl FnMut(&mut C, A) -> Result<Option<V>, E>,
    receiving: impl FnOnce(&mut C) -> Result<bool, E>,
    record: impl FnOnce(&mut C) -> Result<Option<(R, usize)>, E>,
    max_entries: impl FnOnce(&mut C) -> Result<u32, E>,
) -> Result<RedelegationCheck<V, R>, E> {
    use RedelegationCheck::{Allowed, Rejected};
    use RedelegationError as Error;

    if src == dst {
        return Ok(Rejected(Error::SameValidator));
    }
    let Some(destination) = validator(state, dst)? else {
        return Ok(Rejected(Error::MissingDestination));
    };
    let Some(source) = validator(state, src)? else {
        return Ok(Rejected(
            if version == SdkVersion::Celestia(CelestiaSdk::V0_46) {
                Error::MissingDestination
            } else {
                Error::MissingSource
            },
        ));
    };
    if receiving(state)? {
        return Ok(Rejected(Error::Transitive));
    }
    let existing = if let Some((value, count)) = record(state)? {
        if count >= max_entries(state)? as usize {
            return Ok(Rejected(Error::TooManyEntries));
        }
        Some(value)
    } else {
        None
    };
    Ok(Allowed {
        source,
        destination,
        existing,
    })
}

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
