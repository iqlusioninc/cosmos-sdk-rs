//! SDK module addresses and ADR-028 address derivation.
//!
//! These are raw address bytes. Implementations still supply their own
//! Bech32 prefixes, module names and application-specific key encodings.

mod set;

pub use set::{AddressSet, ListError};

use sha2::{Digest as _, Sha256};

/// Traditional 20-byte module account from `address.Module(name)`.
///
/// A call with one empty derivation key uses [`module_with_key`] instead.
#[must_use]
pub fn module(name: &str) -> [u8; 20] {
    let hash = Sha256::digest(name.as_bytes());
    let mut address = [0; 20];
    address.copy_from_slice(&hash[..20]);
    address
}

/// `address.Hash(typ, key)` with a single logical key supplied in pieces.
/// The byte slices are concatenated in order without any framing.
///
/// For `address.Derive(parent, key)`, pass the raw parent address as `typ`.
/// Deriving from an address hashes the parent bytes again.
#[must_use]
pub fn hash(typ: &[u8], key: &[&[u8]]) -> [u8; 32] {
    let mut digest = Sha256::new().chain_update(Sha256::digest(typ));
    for part in key {
        digest.update(part);
    }
    digest.finalize().into()
}

/// 32-byte `address.Module(name, key)`. The SDK separates the module
/// name from the first derivation key with a single zero byte.
///
/// For each further derivation key call [`hash`] with the previous
/// address as the type and the next key as the only key fragment.
#[must_use]
pub fn module_with_key(name: &str, key: &[u8]) -> [u8; 32] {
    hash(b"module", &[name.as_bytes(), &[0], key])
}
