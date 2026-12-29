//! wasmd contract keys and transaction counters used by Gaia and Osmosis.
//!
//! Both releases store raw contract addresses. Only the creator index
//! takes an SDK length-prefixed address. The caller selects the Wasm store,
//! checks address lengths and runs the counter at the appropriate ante step.

use alloc::vec::Vec;

/// Store name for x/wasm.
pub const STORE: &str = "wasm";
/// Prefix for stored code metadata.
pub const CODE: u8 = 1;
/// Prefix for cached code IDs.
pub const PINNED: u8 = 7;
/// The per-height counter entry, including transactions without Wasm messages.
pub const TX_COUNTER: &[u8] = &[8];

fn id_key(prefix: u8, id: u64) -> Vec<u8> {
    [&[prefix][..], &id.to_be_bytes()].concat()
}

/// Code metadata, including the checksum of the executable.
#[must_use]
pub fn code_key(code_id: u64) -> Vec<u8> {
    id_key(CODE, code_id)
}

/// Index entry for a pinned code.
#[must_use]
pub fn pin_key(code_id: u64) -> Vec<u8> {
    id_key(PINNED, code_id)
}

/// Contract metadata, including the active code ID.
#[must_use]
pub fn contract_key(contract: &[u8]) -> Vec<u8> {
    [&[2], contract].concat()
}

/// Prefix for one contract's private state.
#[must_use]
pub fn storage_prefix(contract: &[u8]) -> Vec<u8> {
    [&[3], contract].concat()
}

/// A contract iterator's remaining interval in the underlying SDK store.
/// Full keys are used for gas, contract-local keys for VM results.
#[derive(Debug, PartialEq, Eq)]
pub struct StorageRange {
    start: Vec<u8>,
    end: Option<Vec<u8>>,
    prefix_len: usize,
}

impl StorageRange {
    /// Apply the keeper prefix to the two VM bounds. An omitted end spans
    /// the prefix, while an explicit empty end stops at the prefix itself.
    /// A reversed interval becomes empty for stores requiring ordered bounds.
    #[must_use]
    pub fn new(prefix: &[u8], start: Option<&[u8]>, end: Option<&[u8]>) -> Self {
        let start = [prefix, start.unwrap_or_default()].concat();
        let mut end = end.map_or_else(
            || crate::prefix_end(prefix),
            |upper| Some([prefix, upper].concat()),
        );
        if let Some(upper) = &mut end
            && *upper < start
        {
            upper.clone_from(&start);
        }
        Self {
            start,
            end,
            prefix_len: prefix.len(),
        }
    }

    /// Inclusive full key.
    #[must_use]
    pub fn start(&self) -> &[u8] {
        &self.start
    }

    /// Exclusive full key. No successor exists for an all-0xff prefix.
    #[must_use]
    pub fn end(&self) -> Option<&[u8]> {
        self.end.as_deref()
    }

    /// Consume a key in the remaining interval and return the VM-visible
    /// suffix. Reject out-of-range keys without moving the cursor. A forward
    /// step must retain keys that extend the one just consumed.
    pub fn advance<'a>(&mut self, key: &'a [u8], reverse: bool) -> Option<&'a [u8]> {
        if key < self.start() || self.end().is_some_and(|end| key >= end) {
            return None;
        }
        let suffix = key.get(self.prefix_len..)?;
        if reverse {
            self.end = Some(key.to_vec());
        } else {
            self.start = crate::inclusive_end(key);
        }
        Some(suffix)
    }
}

/// Prefix for the code history of one contract.
#[must_use]
pub fn history_prefix(contract: &[u8]) -> Vec<u8> {
    [&[5], contract].concat()
}

/// An entry in a contract's code history. The first entry has index one.
#[must_use]
pub fn history_key(contract: &[u8], index: u64) -> Vec<u8> {
    [&history_prefix(contract)[..], &index.to_be_bytes()].concat()
}

/// Big-endian absolute transaction position for secondary indexes.
/// Some chains use earlier gas consumption as the index.
#[must_use]
pub fn position(height: u64, index: u64) -> [u8; 16] {
    let mut bytes = [0; 16];
    bytes[..8].copy_from_slice(&height.to_be_bytes());
    bytes[8..].copy_from_slice(&index.to_be_bytes());
    bytes
}

/// Prefix of the contracts using this code.
#[must_use]
pub fn by_code_prefix(code_id: u64) -> Vec<u8> {
    id_key(6, code_id)
}

/// Index a contract by its current code and last update position.
#[must_use]
pub fn by_code_key(code_id: u64, updated: &[u8; 16], contract: &[u8]) -> Vec<u8> {
    [&by_code_prefix(code_id)[..], updated, contract].concat()
}

/// Prefix of all contracts instantiated by this length-prefixed creator.
#[must_use]
pub fn by_creator_prefix(creator_field: &[u8]) -> Vec<u8> {
    [&[9], creator_field].concat()
}

/// Index a contract by its length-prefixed creator and original creation position.
#[must_use]
pub fn by_creator_key(creator_field: &[u8], created: &[u8; 16], contract: &[u8]) -> Vec<u8> {
    [&[9], creator_field, created, contract].concat()
}

/// Encode a height and the next transaction index as 12 bytes.
#[must_use]
pub fn encode_count(height: i64, count: u32) -> Vec<u8> {
    [&height.to_be_bytes()[..], &count.to_be_bytes()].concat()
}

/// Read the counter only if the record has exactly 12 bytes and matches
/// this height. A new block starts with index zero.
#[must_use]
pub fn count_at(height: i64, raw: &[u8]) -> Option<u32> {
    let count = raw.strip_prefix(&height.to_be_bytes())?;
    Some(u32::from_be_bytes(count.try_into().ok()?))
}
