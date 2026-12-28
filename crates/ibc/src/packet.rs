//! ICS-04 classic packet commitments and timeouts.

use crate::Height;
use sha2::{Digest as _, Sha256};

/// A packet expires at either nonzero timeout, including equality.
#[must_use]
pub fn timeout_elapsed(
    timeout_height: Height,
    timeout_timestamp: u64,
    height: Height,
    timestamp: u64,
) -> bool {
    let by_height = !timeout_height.is_zero() && height >= timeout_height;
    let by_time = timeout_timestamp != 0 && timestamp >= timeout_timestamp;
    by_height || by_time
}

/// Commit to the timeout timestamp, revision, height and digest of the exact
/// packet bytes in that order. Pass a zero height for an absent timeout.
#[must_use]
pub fn commit_packet(timeout_timestamp: u64, timeout: Height, data: &[u8]) -> [u8; 32] {
    let mut commitment = Sha256::new();
    commitment.update(timeout_timestamp.to_be_bytes());
    commitment.update(timeout.revision_number.to_be_bytes());
    commitment.update(timeout.revision_height.to_be_bytes());
    commitment.update(Sha256::digest(data));
    commitment.finalize().into()
}

/// Commit to the exact acknowledgement bytes.
#[must_use]
pub fn commit_acknowledgement(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}
