//! ICS-07 consensus state expiration and metadata removal.

use super::{client_key, iteration_key, processed_height_key, processed_time_key};
use crate::{Height, host};
use alloc::vec::Vec;

/// The deadline itself is expired. Like ibc-go's `ClientState.IsExpired`,
/// this compares the trusted time plus the trusting period with host time.
/// The caller validates timestamps and the trusting period.
#[must_use]
pub const fn is_expired(trusted_ns: i128, trusting_period_ns: i128, now_ns: i128) -> bool {
    match trusted_ns.checked_add(trusting_period_ns) {
        Some(deadline) => deadline <= now_ns,
        None => trusting_period_ns < 0,
    }
}

/// Full store keys for one client and counterparty consensus height.
/// Construct each key only when a lookup requires it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsensusKeys<'a> {
    client_id: &'a str,
    height: Height,
}

impl<'a> ConsensusKeys<'a> {
    /// Bind all four keys to the same client and counterparty height.
    #[must_use]
    pub const fn new(client_id: &'a str, height: Height) -> Self {
        Self { client_id, height }
    }

    /// Consensus state, including the counterparty commitment root.
    #[must_use]
    pub fn state(self) -> Vec<u8> {
        host::full_consensus_state_key(self.client_id, self.height)
    }

    /// Local processing time for packet delay verification.
    #[must_use]
    pub fn processed_time(self) -> Vec<u8> {
        client_key(self.client_id, &processed_time_key(self.height))
    }

    /// Local processing height for packet delay verification.
    #[must_use]
    pub fn processed_height(self) -> Vec<u8> {
        client_key(self.client_id, &processed_height_key(self.height))
    }

    /// Binary index for iterating in ascending counterparty height order.
    #[must_use]
    pub fn iteration(self) -> Vec<u8> {
        client_key(self.client_id, &iteration_key(self.height))
    }

    /// Delete the state followed by its three metadata records in keeper
    /// order. During an update, prune only the oldest state if expired,
    /// before testing whether the candidate height is still present.
    #[must_use]
    pub fn deletion_order(self) -> [Vec<u8>; 4] {
        [
            self.state(),
            self.processed_time(),
            self.processed_height(),
            self.iteration(),
        ]
    }
}
