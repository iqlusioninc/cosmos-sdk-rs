//! Cosmos SDK and ibc-go v1 capability keys and ordered owners.
//!
//! Only applications that mount the capability keeper use these keys.
//! The application controls the persistent store and any memory index.
#![no_std]

extern crate alloc;

use alloc::{format, vec::Vec};

/// Name of the persistent capability store.
pub const STORE_KEY: &str = "capability";
/// Next unused index, stored as a big-endian u64.
pub const KEY_INDEX: &[u8] = b"index";
/// Prefix of the owner sets.
pub const KEY_PREFIX_INDEX_CAPABILITY: &[u8] = b"capability_index";

/// Big-endian index used in the persistent and memory stores.
#[must_use]
pub const fn index_to_key(index: u64) -> [u8; 8] {
    index.to_be_bytes()
}

/// SDK `BigEndianToUint64` semantics. Empty means zero. A long input
/// uses the first eight bytes. A short nonempty input is malformed.
#[must_use]
pub fn index_from_key(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() {
        return Some(0);
    }
    Some(u64::from_be_bytes(*bytes.first_chunk()?))
}

/// Key of the persistent owner record at this index.
#[must_use]
pub fn owners_key(index: u64) -> Vec<u8> {
    [KEY_PREFIX_INDEX_CAPABILITY, &index_to_key(index)].concat()
}

/// Strict inverse for iterating over persistent keys. Never alias a
/// truncated or extended key to a real owner record.
#[must_use]
pub fn owners_index(key: &[u8]) -> Option<u64> {
    let suffix = key.strip_prefix(KEY_PREFIX_INDEX_CAPABILITY)?;
    Some(u64::from_be_bytes(suffix.try_into().ok()?))
}

/// In-memory reverse lookup by exact module and capability name.
#[must_use]
pub fn rev_capability_key(module: &str, name: &str) -> Vec<u8> {
    format!("{module}/rev/{name}").into_bytes()
}

/// In-memory forward lookup. Rust uses the unique index in the same
/// 16-character space as the Go capability pointer.
#[must_use]
pub fn fwd_capability_key(module: &str, index: u64) -> Vec<u8> {
    format!("{module}/fwd/{index:016x}").into_bytes()
}

/// A borrowed entry in a capability's ordered owner set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner<'a> {
    /// Module that claimed this capability.
    pub module: &'a str,
    /// Port, channel or other module-specific name.
    pub name: &'a str,
}

impl<'a> Owner<'a> {
    fn bytes(self) -> impl Iterator<Item = u8> + 'a {
        self.module
            .bytes()
            .chain(core::iter::once(b'/'))
            .chain(self.name.bytes())
    }

    /// Find the insertion point and exact membership in a sorted SDK
    /// owner set. Compare the joined key without allocating strings.
    /// The final equality test compares both fields separately.
    #[must_use]
    pub fn position<T>(self, owners: &[T], view: impl Fn(&T) -> Owner<'_>) -> (usize, bool) {
        let i = owners.partition_point(|o| view(o).bytes().lt(self.bytes()));
        (i, owners.get(i).is_some_and(|item| view(item) == self))
    }
}
