//! The Cosmos SDK multistore commitment, independent of the database.
//!
//! The SDK commits a simple map from store name to IAVL root. Heights
//! accompany the roots on disk but do not enter the map. Rebuilding the
//! whole map lets RPC clients check that no mounted store was omitted.

use std::{borrow::Borrow, collections::BTreeSet};

use prost::encoding::{encode_varint, encoded_len_varint};
use sha2::{Digest as _, Sha256};

use crate::Hash;

/// Commitment information for one committed store version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitId {
    /// Committed store version.
    pub version: i64,
    /// Committed root hash.
    pub hash: Hash,
}

impl CommitId {
    /// A store that has never been committed.
    #[must_use]
    pub fn zero() -> Self {
        Self {
            version: 0,
            hash: Sha256::digest([]).into(),
        }
    }

    /// Whether the version and root both equal the initial values.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        *self == Self::zero()
    }
}

/// A mounted store at a particular application height.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreInfo {
    /// Store name, ordered by the bytes Go uses for the name.
    pub name: String,
    /// A v0.46 memory store has no commit ID. Its empty byte string
    /// differs from the 32-byte hash of an empty IAVL tree.
    pub commit_id: Option<CommitId>,
}

impl StoreInfo {
    /// Bytes used as the value in the SDK's simple map.
    #[must_use]
    pub fn hash(&self) -> &[u8] {
        self.commit_id.as_ref().map_or(&[], |id| &id.hash)
    }

    /// Length-prefixed key and prehashed value, before the `CometBFT`
    /// leaf tag. Proof generators should use this exact representation.
    #[must_use]
    pub fn leaf_bytes(&self) -> Vec<u8> {
        let key = self.name.as_bytes();
        let value = Sha256::digest(self.hash());
        let mut bytes =
            Vec::with_capacity(encoded_len_varint(key.len() as u64) + key.len() + 1 + value.len());
        encode_varint(key.len() as u64, &mut bytes);
        bytes.extend(key);
        encode_varint(value.len() as u64, &mut bytes);
        bytes.extend(value);
        bytes
    }
}

/// An invalid mounted store list cannot define an SDK commitment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    /// Empty store name.
    Empty,
    /// The first name that occurs twice, in input order.
    Duplicate(String),
}

impl std::fmt::Display for NameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => f.write_str("empty store name"),
            Self::Duplicate(name) => write!(f, "duplicate store name: {name}"),
        }
    }
}

impl std::error::Error for NameError {}

/// Validate and sort an owned store list. The caller is responsible for
/// validating persisted versions, which play no role in the app hash.
///
/// # Errors
///
/// Returns the first empty or repeated store name, in input order.
pub fn sorted_store_infos(mut stores: Vec<StoreInfo>) -> Result<Vec<StoreInfo>, NameError> {
    sort_by_name(&mut stores)?;
    Ok(stores)
}

fn sort_by_name<T: Borrow<StoreInfo>>(stores: &mut [T]) -> Result<(), NameError> {
    let mut names = BTreeSet::new();
    for store in stores.iter() {
        let name = &store.borrow().name;
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if !names.insert(name) {
            return Err(NameError::Duplicate(name.clone()));
        }
    }
    stores.sort_unstable_by(|a, b| a.borrow().name.cmp(&b.borrow().name));
    Ok(())
}

/// Rebuild the app hash from all mounted stores in any order. The
/// application selects which stores participate, including the legacy
/// SDK's memory stores. Compare to the app hash in the next trusted header.
///
/// # Errors
///
/// Returns the first empty or repeated store name.
pub fn commit_info_hash(stores: &[StoreInfo]) -> Result<Hash, NameError> {
    let mut ordered: Vec<_> = stores.iter().collect();
    sort_by_name(&mut ordered)?;
    Ok(simple_root(&ordered))
}

// CometBFT's split is the largest power of two strictly below the
// length. Recursion depth is bounded by the bit width of usize.
fn simple_root(ordered: &[&StoreInfo]) -> Hash {
    match ordered {
        [] => Sha256::digest([]).into(),
        [leaf] => Sha256::new()
            .chain_update([0])
            .chain_update(leaf.leaf_bytes())
            .finalize()
            .into(),
        _ => {
            let split = ordered.len().next_power_of_two() / 2;
            let (left, right) = ordered.split_at(split);
            Sha256::new()
                .chain_update([1])
                .chain_update(simple_root(left))
                .chain_update(simple_root(right))
                .finalize()
                .into()
        }
    }
}
