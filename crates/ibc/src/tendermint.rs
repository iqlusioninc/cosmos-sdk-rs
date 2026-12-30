//! Consensus history and store keys for the ICS-07 Tendermint light client.

mod delay;
mod pruning;
mod recovery;
mod restore;
pub use delay::{Delay, DelayError};
pub use pruning::{ConsensusKeys, is_expired};
pub use recovery::{ClientStatus, RecoveryState, status};
pub use restore::{Recovered, RestoreError, SubstituteError};

use crate::Height;
use alloc::{format, vec::Vec};

/// `KeyIterateConsensusStatePrefix`.
pub const KEY_ITERATE_CONSENSUS_STATE_PREFIX: &str = "iterateConsensusStates";

/// Prefix a relative key with the client store path.
#[must_use]
pub fn client_key(client_id: &str, suffix: &[u8]) -> Vec<u8> {
    [
        crate::host::client_store_prefix(client_id).as_bytes(),
        suffix,
    ]
    .concat()
}

/// Relative key of a consensus state. Also stored as the iteration index value.
#[must_use]
pub fn consensus_state_key(h: Height) -> Vec<u8> {
    format!(
        "{}/{}",
        crate::host::KEY_CONSENSUS_STATE_PREFIX,
        crate::host::height_string(h)
    )
    .into_bytes()
}

/// Relative key for the host time when this consensus state was processed.
#[must_use]
pub fn processed_time_key(h: Height) -> Vec<u8> {
    [consensus_state_key(h).as_slice(), b"/processedTime"].concat()
}

/// Relative key for the host height when this consensus state was processed.
#[must_use]
pub fn processed_height_key(h: Height) -> Vec<u8> {
    [consensus_state_key(h).as_slice(), b"/processedHeight"].concat()
}

fn big_endian_height(h: Height) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&h.revision_number.to_be_bytes());
    out[8..].copy_from_slice(&h.revision_height.to_be_bytes());
    out
}

/// Relative index key. Big-endian heights preserve revision and height order.
#[must_use]
pub fn iteration_key(h: Height) -> Vec<u8> {
    [
        KEY_ITERATE_CONSENSUS_STATE_PREFIX.as_bytes(),
        &big_endian_height(h),
    ]
    .concat()
}

/// Decode one relative iteration key, requiring the full prefix and exactly two integers.
#[must_use]
pub fn height_from_iteration_key(key: &[u8]) -> Option<Height> {
    let suffix = key.strip_prefix(KEY_ITERATE_CONSENSUS_STATE_PREFIX.as_bytes())?;
    let (revision, height) = suffix.split_at_checked(8)?;
    Some(Height::new(
        u64::from_be_bytes(revision.try_into().ok()?),
        u64::from_be_bytes(height.try_into().ok()?),
    ))
}

/// Return relative metadata writes in ibc-go order. The state height belongs to
/// the counterparty. Processing height and time belong to the local chain.
#[must_use]
pub fn consensus_metadata(
    height: Height,
    processed_height: Height,
    processed_ns: u64,
) -> [(Vec<u8>, Vec<u8>); 3] {
    [
        (
            processed_time_key(height),
            processed_ns.to_be_bytes().to_vec(),
        ),
        (
            processed_height_key(height),
            crate::host::height_string(processed_height).into_bytes(),
        ),
        (iteration_key(height), consensus_state_key(height)),
    ]
}

/// Check the time of a verified header at a previously absent height.
/// Callers resolve both immediate neighbors before pruning. At an occupied
/// height ibc-go instead compares the full decoded consensus states.
#[must_use]
pub fn header_time_in_order(
    previous_ns: Option<i128>,
    proposed_ns: i128,
    next_ns: Option<i128>,
) -> bool {
    previous_ns.is_none_or(|time| time < proposed_ns)
        && next_ns.is_none_or(|time| proposed_ns < time)
}

/// Storage action for a verified, non-conflicting ICS-07 header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConsensusUpdate {
    /// Leave the original consensus state and processing metadata unchanged.
    Duplicate,
    /// Store client, consensus state and metadata while keeping the latest height.
    Insert,
    /// Update the client's latest height and store all five records.
    Advance,
}

impl ConsensusUpdate {
    /// ibc-go checks for an existing state after any pruning required by the
    /// execution mode. The caller reports whether the candidate still exists.
    #[must_use]
    pub fn after_prune(latest: Height, candidate: Height, stored: bool) -> Self {
        if stored {
            Self::Duplicate
        } else if candidate > latest {
            Self::Advance
        } else {
            Self::Insert
        }
    }
}
