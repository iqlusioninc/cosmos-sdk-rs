//! Token factory store keys. Creator addresses are Bech32 text and the
//! denomination includes the complete `factory/` prefix.

use alloc::vec::Vec;

/// Token factory module and IAVL store.
pub const STORE: &str = "tokenfactory";

/// Denomination to its current admin's authority metadata.
#[must_use]
pub fn authority_key(denom: &str) -> Vec<u8> {
    [b"denoms|", denom.as_bytes(), b"|authoritymetadata"].concat()
}

/// Osmosis checks this key before dispatching a bank transfer hook.
#[must_use]
pub fn before_send_hook_key(denom: &str) -> Vec<u8> {
    [b"denoms|", denom.as_bytes(), b"|beforesendhook"].concat()
}

/// Prefix of the denominations indexed by one creator.
#[must_use]
pub fn creator_prefix(creator: &str) -> Vec<u8> {
    [b"creator|", creator.as_bytes(), b"|"].concat()
}

/// Index entry written when a creator registers a denomination.
#[must_use]
pub fn creator_key(creator: &str, denom: &str) -> Vec<u8> {
    let mut key = creator_prefix(creator);
    key.extend_from_slice(denom.as_bytes());
    key
}
