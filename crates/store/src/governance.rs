//! Proposal, deposit, vote and deadline keys in the x/gov store.

use alloc::vec::Vec;
use cosmos_sdk_types::time::sortable;
use cosmos_sdk_version::{SdkVersion, StoreLayout};

/// Proposals indexed by numeric ID.
pub const PROPOSALS: u8 = 0x00;
/// Voting deadlines, followed by the proposal ID.
pub const ACTIVE_QUEUE: u8 = 0x01;
/// Deposit deadlines, followed by the proposal ID.
pub const INACTIVE_QUEUE: u8 = 0x02;
/// Next proposal ID, stored as a big-endian u64.
pub const PROPOSAL_ID: u8 = 0x03;
/// Index of proposals in the voting period in the collections keeper.
pub const VOTING_PERIOD: u8 = 0x04;
/// Deposits indexed by proposal and depositor.
pub const DEPOSITS: u8 = 0x10;
/// Votes indexed by proposal and voter.
pub const VOTES: u8 = 0x20;
/// Module parameters on collections releases.
pub const PARAMS: u8 = 0x30;

/// Legacy governance reads separate parameters from x/params.
#[must_use]
pub const fn params(sdk: SdkVersion) -> Option<[u8; 1]> {
    match sdk.store_layout() {
        StoreLayout::Legacy => None,
        StoreLayout::Collections => Some([PARAMS]),
    }
}

/// A fixed-width SDK prefix and a big-endian proposal number.
#[must_use]
pub fn id_key(prefix: u8, id: u64) -> [u8; 9] {
    let mut key = [0; 9];
    key[0] = prefix;
    key[1..].copy_from_slice(&id.to_be_bytes());
    key
}

/// Proposal record, independent of status.
#[must_use]
pub fn proposal(id: u64) -> [u8; 9] {
    id_key(PROPOSALS, id)
}

fn by_time(queue: u8, seconds: i64, nanos: i32) -> Vec<u8> {
    let stamp = sortable(seconds, nanos);
    let mut key = Vec::with_capacity(1 + stamp.len() + 8);
    key.push(queue);
    key.extend_from_slice(stamp.as_bytes());
    key
}

/// A deposit or voting deadline. Pass [`INACTIVE_QUEUE`] or [`ACTIVE_QUEUE`].
/// The time field retains all nine fractional digits. The queue value
/// contains the same eight big-endian bytes as the ID suffix.
#[must_use]
pub fn queue_key(queue: u8, seconds: i64, nanos: i32, id: u64) -> Vec<u8> {
    let mut key = by_time(queue, seconds, nanos);
    key.extend_from_slice(&id.to_be_bytes());
    key
}

/// Exclusive end of the scan for deadlines at or before a block time.
/// Advancing the time prefix includes every ID at the boundary.
#[must_use]
pub fn queue_end(queue: u8, seconds: i64, nanos: i32) -> Option<Vec<u8>> {
    crate::prefix_end(&by_time(queue, seconds, nanos))
}

/// Prefix for all deposits to one proposal.
#[must_use]
pub fn deposits(id: u64) -> [u8; 9] {
    id_key(DEPOSITS, id)
}

/// Key of one deposit. Supply the address with its length byte from
/// [`crate::length_prefixed`]. Later payments add to this record.
#[must_use]
pub fn deposit(id: u64, depositor_field: &[u8]) -> Vec<u8> {
    [&deposits(id)[..], depositor_field].concat()
}

/// The legacy keeper loads the proposal itself to check its status.
/// Collections keepers test membership in this index instead.
#[must_use]
pub fn voting_period(sdk: SdkVersion, id: u64) -> Option<[u8; 9]> {
    match sdk.store_layout() {
        StoreLayout::Legacy => None,
        StoreLayout::Collections => Some(id_key(VOTING_PERIOD, id)),
    }
}

/// Prefix for scanning or deleting all votes for one proposal.
#[must_use]
pub fn votes(id: u64) -> [u8; 9] {
    id_key(VOTES, id)
}

/// Key of one vote. Pass the voter field with its SDK length byte, as
/// produced by [`crate::length_prefixed`]. A later vote replaces this key.
#[must_use]
pub fn vote(id: u64, voter_field: &[u8]) -> Vec<u8> {
    [&votes(id)[..], voter_field].concat()
}
