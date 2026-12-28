//! Keys for delegated execution (x/authz) and spending fees on another
//! account's behalf (x/feegrant). These modules order the same two
//! addresses differently. Supply the address fields in wire form, with
//! their SDK length byte. A missing authz address contributes no bytes.
#![expect(
    clippy::similar_names,
    reason = "granter and grantee are the SDK roles in both modules"
)]

use alloc::vec::Vec;

/// Grant prefix in the authz store.
pub const AUTHORIZATION: u8 = 1;
/// Allowance prefix in the feegrant store.
pub const ALLOWANCE: u8 = 0;

/// The primary authorization key holds the granter first and the complete
/// message type URL last. The URL has no length prefix.
#[must_use]
pub fn authorization(granter_field: &[u8], grantee_field: &[u8], type_url: &[u8]) -> Vec<u8> {
    [&[AUTHORIZATION][..], granter_field, grantee_field, type_url].concat()
}

/// The primary fee allowance index groups grants by grantee.
#[must_use]
pub fn allowance(granter_field: &[u8], grantee_field: &[u8]) -> Vec<u8> {
    [&[ALLOWANCE][..], grantee_field, granter_field].concat()
}

/// The expiry index belongs to the same store as its primary key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expiry {
    /// One queue item groups all message types for this address pair.
    Authz,
    /// The queue entry for a fee allowance has an empty value.
    Feegrant,
}

impl Expiry {
    /// First byte of every queue key in this module.
    #[must_use]
    pub const fn prefix(self) -> u8 {
        match self {
            Self::Authz => 2,
            Self::Feegrant => 1,
        }
    }

    /// Time is the byte representation from the SDK's `FormatTimeBytes`.
    /// The suffix contains the two address fields in primary key order.
    /// Callers reproducing historical deletion order supply the exact
    /// suffix used by that keeper.
    #[must_use]
    pub fn key(self, expiration: &[u8], suffix: &[u8]) -> Vec<u8> {
        [&[self.prefix()][..], expiration, suffix].concat()
    }

    /// Exclusive upper bound for the expiry scan. The SDK appends zero
    /// to the timestamp prefix. A normal grant with that exact expiry
    /// still sorts beyond this bound because its first address is nonempty.
    #[must_use]
    pub fn scan_end(self, now: &[u8]) -> Vec<u8> {
        self.key(now, &[0])
    }
}

/// A complete grant queue entry in the authz store.
#[must_use]
pub fn authorization_expiry(
    expiration: &[u8],
    granter_field: &[u8],
    grantee_field: &[u8],
) -> Vec<u8> {
    [
        &[Expiry::Authz.prefix()][..],
        expiration,
        granter_field,
        grantee_field,
    ]
    .concat()
}

/// Gas charged for each visited message type in an authz expiry entry.
pub const QUEUE_GAS_PER_ITERATION: u64 = 20;

/// Remove a grant's message type by replacing it with the final entry.
/// Return true when the caller must store the changed list, even if empty.
/// A missing queue key is a separate keeper error.
///
/// # Errors
/// Returns the first meter error without modifying the queue.
pub fn remove_from_queue<T: AsRef<str>, E>(
    urls: &mut Vec<T>,
    target: &str,
    mut charge: impl FnMut(u64) -> Result<(), E>,
) -> Result<bool, E> {
    for (index, url) in urls.iter().enumerate() {
        charge(QUEUE_GAS_PER_ITERATION)?;
        if url.as_ref() == target {
            urls.swap_remove(index);
            return Ok(true);
        }
    }
    Ok(false)
}
