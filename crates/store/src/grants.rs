//! Keys for delegated execution (x/authz) and spending fees on another
//! account's behalf (x/feegrant). These modules order the same two
//! addresses differently. Supply the address fields in wire form, with
//! their SDK length byte. A missing authz address contributes no bytes.
#![expect(
    clippy::similar_names,
    reason = "granter and grantee are the SDK roles in both modules"
)]

use alloc::vec::Vec;
use cosmos_sdk_types::time::{SORTABLE_TIME_LEN, parse_time_bytes};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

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

/// Maximum number of expiration rows visited by the selected `BeginBlock`
/// hook. A row can contain several message types. `None` drains the range.
#[must_use]
pub const fn begin_block_limit(version: SdkVersion) -> Option<usize> {
    match version {
        SdkVersion::Celestia(CelestiaSdk::V0_46)
        | SdkVersion::UpstreamV0_53_9
        | SdkVersion::OsmosisV0_50_14V30 => None,
        SdkVersion::Celestia(_) => Some(200),
    }
}

/// Borrowed queue entry selected by an authz expiry scan. Each address
/// retains its length prefix for reconstructing the primary keys.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExpiredAuthorization<'a> {
    key: &'a [u8],
    granter: &'a [u8],
    grantee: &'a [u8],
}

impl<'a> ExpiredAuthorization<'a> {
    /// Decode one complete grant queue key. The caller enforces the time
    /// boundary using the host's block time and [`Expiry::scan_end`].
    #[must_use]
    pub fn parse(key: &'a [u8]) -> Option<Self> {
        fn field(data: &[u8]) -> Option<(&[u8], &[u8])> {
            let size = usize::from(*data.first()?);
            if size == 0 {
                return None;
            }
            data.split_at_checked(size + 1)
        }

        let fields = key.strip_prefix(&[Expiry::Authz.prefix()])?;
        let (stamp, addresses) = fields.split_at_checked(SORTABLE_TIME_LEN)?;
        parse_time_bytes(stamp)?;
        let (granter, rest) = field(addresses)?;
        let (grantee, tail) = field(rest)?;
        if !tail.is_empty() {
            return None;
        }
        Some(Self {
            key,
            granter,
            grantee,
        })
    }

    /// Delete the queue key first and then each authorization in the
    /// original protobuf order. The host decodes the list of type URLs.
    ///
    /// # Errors
    /// Returns immediately on the first store error.
    pub fn delete<T: AsRef<[u8]>, E>(
        self,
        urls: impl IntoIterator<Item = T>,
        mut delete: impl FnMut(&[u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        delete(self.key)?;
        for url in urls {
            delete(&authorization(self.granter, self.grantee, url.as_ref()))?;
        }
        Ok(())
    }
}
