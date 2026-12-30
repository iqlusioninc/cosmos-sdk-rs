//! Proposal voting keys in the x/gov store.

use alloc::vec::Vec;
use cosmos_sdk_version::{SdkVersion, StoreLayout};

/// Prefix used by all supported releases for proposal votes.
pub const VOTES: u8 = 0x20;
/// Index of proposals in the voting period in the collections keeper.
pub const VOTING_PERIOD: u8 = 0x04;

fn proposal(prefix: u8, id: u64) -> [u8; 9] {
    let mut key = [0; 9];
    key[0] = prefix;
    key[1..].copy_from_slice(&id.to_be_bytes());
    key
}

/// The legacy keeper loads the proposal itself to check its status.
/// Collections keepers test membership in this index instead.
#[must_use]
pub fn voting_period(sdk: SdkVersion, id: u64) -> Option<[u8; 9]> {
    match sdk.store_layout() {
        StoreLayout::Legacy => None,
        StoreLayout::Collections => Some(proposal(VOTING_PERIOD, id)),
    }
}

/// Prefix for scanning or deleting all votes for one proposal.
#[must_use]
pub fn votes(id: u64) -> [u8; 9] {
    proposal(VOTES, id)
}

/// Key of one vote. Pass the voter field with its SDK length byte, as
/// produced by [`crate::length_prefixed`]. A later vote replaces this key.
#[must_use]
pub fn vote(id: u64, voter_field: &[u8]) -> Vec<u8> {
    [&votes(id)[..], voter_field].concat()
}
