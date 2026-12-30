//! Tendermint state recovery after the host's client status and height checks.

use super::RecoveryState;
use crate::{Height, IbcGo};
use alloc::{format, string::String};

/// Light-client error before the keeper or message server adds its context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubstituteError {
    /// The two clients have incompatible immutable parameters.
    Different,
    /// The substitute has no consensus state at its latest height.
    MissingConsensus,
    /// A processing height is missing or cannot be parsed.
    MissingHeight,
    /// A processing time is missing.
    MissingTime,
}

impl SubstituteError {
    /// SDK client error code.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::Different => 27,
            Self::MissingConsensus => 7,
            Self::MissingHeight | Self::MissingTime => 23,
        }
    }

    /// The light client's detail for a host that supplies the registered SDK error.
    #[must_use]
    pub const fn detail(self) -> &'static str {
        match self {
            Self::Different => "subject client state does not match substitute client state",
            Self::MissingConsensus => {
                "unable to retrieve latest consensus state for substitute client"
            }
            Self::MissingHeight => {
                "unable to retrieve processed height for substitute client latest height"
            }
            Self::MissingTime => {
                "unable to retrieve processed time for substitute client latest height"
            }
        }
    }

    /// Full keeper error. The v8 keeper wraps a substitute validation
    /// failure. In v10 the light client module returns it directly.
    #[must_use]
    pub fn keeper_log(self, host: IbcGo) -> String {
        let prefix = match host {
            IbcGo::V8 => "failed to validate substitute client: ",
            IbcGo::V10 => "",
        };
        let description = match self {
            Self::Different => "invalid client state substitute",
            Self::MissingConsensus => "consensus state not found",
            Self::MissingHeight | Self::MissingTime => "unable to update light client",
        };
        format!("{prefix}{}: {description}", self.detail())
    }
}

/// An unavailable proof or failed store operation must not become a
/// governance proposal result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestoreError<E> {
    /// Propagate the original host error.
    Source(E),
    /// The light client rejected the substitution.
    Keeper(SubstituteError),
}

/// The subject's updated fields and the substitute's processing metadata.
/// The host persists the metadata and iteration index before the client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovered<T> {
    /// Validated updated subject.
    pub client: T,
    /// Height on the host at which the substitute was updated.
    pub processed_height: Height,
    /// Time of that update on the host in Unix nanoseconds.
    pub processed_time_ns: u64,
}

impl<Spec: PartialEq, Period> RecoveryState<'_, Spec, Period> {
    /// Apply the Tendermint keeper's exact access order, including the
    /// subject status recheck after matching parameters. Use a cache for
    /// all writes. The keeper copies consensus state before reading metadata.
    ///
    /// # Errors
    /// Discard the cache on any error. Only a keeper failure represents
    /// a known client rejection.
    pub fn restore<S, E>(
        self,
        substitute: Self,
        store: &mut S,
        recheck: impl FnOnce(&mut S) -> Result<(), E>,
        copy_consensus: impl FnOnce(&mut S, Height) -> Result<bool, E>,
        processed_height: impl FnOnce(&mut S, Height) -> Result<Option<Height>, E>,
        processed_time: impl FnOnce(&mut S, Height) -> Result<Option<u64>, E>,
    ) -> Result<Recovered<Self>, RestoreError<E>> {
        use RestoreError::{Keeper, Source};
        let client = self
            .recovered(substitute)
            .ok_or(Keeper(SubstituteError::Different))?;
        recheck(store).map_err(Source)?;
        let height = client.latest_height;
        if !copy_consensus(store, height).map_err(Source)? {
            return Err(Keeper(SubstituteError::MissingConsensus));
        }
        let local = processed_height(store, height)
            .map_err(Source)?
            .ok_or(Keeper(SubstituteError::MissingHeight))?;
        let time = processed_time(store, height)
            .map_err(Source)?
            .ok_or(Keeper(SubstituteError::MissingTime))?;
        Ok(Recovered {
            client,
            processed_height: local,
            processed_time_ns: time,
        })
    }
}
