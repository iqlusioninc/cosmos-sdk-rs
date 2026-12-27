//! Store keys shared by Cosmos SDK applications.
//!
//! Key builders that take an address field accept its SDK length-prefixed
//! bytes. The application validates the address and denomination first.
//! This keeps address formats and Go string conversion out of the key codec.
#![no_std]

extern crate alloc;

use alloc::vec::Vec;
use core::num::TryFromIntError;

pub mod auth;
pub mod bank;
pub mod distribution;
pub mod grants;
pub mod staking;
pub mod tokenfactory;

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
