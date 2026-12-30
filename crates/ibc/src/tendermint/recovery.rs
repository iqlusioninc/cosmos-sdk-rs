//! ICS-07 status and client recovery in ibc-go v8 and v10.

use super::is_expired;
use crate::Height;
use alloc::string::String;

/// The light client's own status. The host checks authorization separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientStatus {
    /// The client is frozen at a nonzero height.
    Frozen,
    /// The latest consensus state is absent or its trusting period has elapsed.
    Expired,
    /// The consensus timestamp can also be used to check packet timeouts.
    Active {
        /// Timestamp at the latest client height in Unix nanoseconds.
        trusted_ns: i128,
    },
}

impl ClientStatus {
    /// Status string returned by the client keeper.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Frozen => "Frozen",
            Self::Expired => "Expired",
            Self::Active { .. } => "Active",
        }
    }
}

/// Check the freeze flag before reading the latest consensus timestamp.
/// The caller supplies the decoded duration and host time in nanoseconds.
///
/// # Errors
/// Propagates an error reading the consensus state.
pub fn status<E>(
    frozen_height: Height,
    trusting_period_ns: i128,
    now_ns: i128,
    latest_time: impl FnOnce() -> Result<Option<i128>, E>,
) -> Result<ClientStatus, E> {
    if !frozen_height.is_zero() {
        return Ok(ClientStatus::Frozen);
    }
    match latest_time()? {
        Some(trusted_ns) if !is_expired(trusted_ns, trusting_period_ns, now_ns) => {
            Ok(ClientStatus::Active { trusted_ns })
        }
        _ => Ok(ClientStatus::Expired),
    }
}

/// Borrowed client state used by the Tendermint recovery handler.
/// Both inputs use the same decoded proof specification type. The adapter
/// supplies normalized non-nullable fields and retains its duration type
/// so that the substitute's trusting period can be copied without rounding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryState<'a, Spec, Period> {
    /// Counterparty chain identifier.
    pub chain_id: &'a str,
    /// Numerator and denominator, compared without reducing the fraction.
    pub trust_level: (u64, u64),
    /// Duration copied from the substitute.
    pub trusting_period: Period,
    /// Counterparty unbonding period in nanoseconds.
    pub unbonding_period_ns: i128,
    /// Permitted clock drift in nanoseconds.
    pub max_clock_drift_ns: i128,
    /// Nonzero when the client is frozen.
    pub frozen_height: Height,
    /// Latest counterparty height.
    pub latest_height: Height,
    /// Ordered commitment proof specifications.
    pub proof_specs: &'a [Spec],
    /// Ordered upgrade path components.
    pub upgrade_path: &'a [String],
    /// Deprecated flag retained from the subject.
    pub allow_update_after_expiry: bool,
    /// Deprecated flag retained from the subject.
    pub allow_update_after_misbehaviour: bool,
}

impl<Spec: PartialEq, Period> RecoveryState<'_, Spec, Period> {
    /// Compute the updated subject for a matching substitute. Run the ICS-02
    /// status and height checks first. The keeper must still copy the consensus
    /// state and processing metadata before persisting this result.
    #[must_use]
    pub fn recovered(mut self, substitute: Self) -> Option<Self> {
        if self.trust_level != substitute.trust_level
            || self.unbonding_period_ns != substitute.unbonding_period_ns
            || self.max_clock_drift_ns != substitute.max_clock_drift_ns
            || self.proof_specs != substitute.proof_specs
            || self.upgrade_path != substitute.upgrade_path
        {
            return None;
        }
        self.frozen_height = Height::default();
        self.latest_height = substitute.latest_height;
        self.chain_id = substitute.chain_id;
        self.trusting_period = substitute.trusting_period;
        Some(self)
    }
}
