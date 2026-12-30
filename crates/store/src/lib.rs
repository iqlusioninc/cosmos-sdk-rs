//! Store keys shared by Cosmos SDK applications.
//!
//! Address fields normally carry the SDK length prefix. The wasmd module
//! documents its raw contract addresses. The application validates the address and denomination first.
//! This keeps address formats and Go string conversion out of the key codec.
#![no_std]

extern crate alloc;

use alloc::vec::Vec;
use core::num::TryFromIntError;

pub mod auth;
pub mod bank;
pub mod distribution;
pub mod governance;
pub mod grants;
pub mod slashing;
pub mod staking;
pub mod tokenfactory;
pub mod wasmd;

/// Encode an SDK address field, including its length.
///
/// # Errors
///
/// Addresses longer than 255 bytes cannot be encoded.
pub fn length_prefixed(address: &[u8]) -> Result<Vec<u8>, TryFromIntError> {
    let len = u8::try_from(address.len())?;
    let mut field = Vec::with_capacity(address.len() + 1);
    field.push(len);
    field.extend_from_slice(address);
    Ok(field)
}

/// Start a single-address key with the module prefix and encoded field.
#[must_use]
pub fn address_key(prefix: u8, address_field: &[u8]) -> Vec<u8> {
    [&[prefix][..], address_field].concat()
}

/// Return the exclusive upper bound for a scan of every key with `prefix`.
///
/// This is the SDK's `PrefixEndBytes`. A prefix of all `0xff` bytes, like
/// the empty prefix, has no finite upper bound. A bounded scan must start
/// at the original prefix, including any trailing `0xff` bytes.
#[must_use]
pub fn prefix_end(prefix: &[u8]) -> Option<Vec<u8>> {
    let index = prefix.iter().rposition(|&byte| byte != u8::MAX)?;
    let mut end = prefix[..=index].to_vec();
    end[index] += 1;
    Some(end)
}

/// Convert an inclusive last key to an exclusive upper bound.
///
/// The SDK's `InclusiveEndBytes` includes the key itself and excludes all
/// its extensions. Use [`prefix_end`] to include the extensions as well.
#[must_use]
pub fn inclusive_end(key: &[u8]) -> Vec<u8> {
    let mut end = Vec::with_capacity(key.len() + 1);
    end.extend_from_slice(key);
    end.push(0);
    end
}

#[cfg(test)]
mod tests {
    use super::{inclusive_end, prefix_end};
    use alloc::{vec, vec::Vec};

    #[test]
    fn prefix_carry_stops_at_the_last_non_maximum_byte() {
        assert_eq!(prefix_end(b""), None);
        assert_eq!(prefix_end(&[0xff; 32]), None);
        assert_eq!(prefix_end(&[0, 0xff, 0xff]), Some(vec![1]));
        assert_eq!(prefix_end(&[0x12, 0xfe, 0xff]), Some(vec![0x12, 0xff]));
        assert_eq!(prefix_end(&[0xff, 0]), Some(vec![0xff, 1]));
    }

    #[test]
    fn half_open_scans_cover_exactly_the_intended_keys() {
        // Include keys shorter and longer than a prefix, and both sides
        // of carries and trailing zeroes.
        let mut keys: Vec<Vec<u8>> = vec![vec![]];
        let mut first = 0;
        for _ in 0..4 {
            let limit = keys.len();
            for i in first..limit {
                for byte in [0, 1, 0xfe, 0xff] {
                    let mut next = keys[i].clone();
                    next.push(byte);
                    keys.push(next);
                }
            }
            first = limit;
        }
        for start in &keys {
            let end = prefix_end(start);
            let after = inclusive_end(start);
            for key in &keys {
                let in_range = key >= start && end.as_ref().is_none_or(|limit| key < limit);
                assert_eq!(in_range, key.starts_with(start));
                assert_eq!(key < &after, key <= start);
            }
        }
    }
}
