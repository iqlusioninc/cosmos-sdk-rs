//! Staking keys shared by vote and reward processing. Each address field
//! includes its one-byte SDK length prefix.

use alloc::string::ToString;
use alloc::vec::Vec;
use cosmos_sdk_version::StoreLayout;

/// Validator records by operator address.
pub const VALIDATORS: u8 = 0x21;
/// Index from consensus address to operator.
pub const VALIDATORS_BY_CONS_ADDR: u8 = 0x22;
/// Delegations by delegator and validator.
pub const DELEGATION: u8 = 0x31;

/// Key of the staking delegation.
#[must_use]
pub fn delegation(delegator_field: &[u8], validator_field: &[u8]) -> Vec<u8> {
    [&[DELEGATION][..], delegator_field, validator_field].concat()
}

/// Validator history by block height.
pub const HISTORICAL_INFO: u8 = 0x50;
/// The end-block validator updates. An empty list still writes this key.
pub const VALIDATOR_UPDATES: &[u8] = &[0x61];

/// Historical records are decimal in the legacy layout and fixed-width
/// big-endian in collections. Callers performing a migration may need both
/// formats in one transaction.
#[must_use]
pub fn historical_info(layout: StoreLayout, height: i64) -> Vec<u8> {
    let prefix = &[HISTORICAL_INFO][..];
    match layout {
        StoreLayout::Legacy => [prefix, height.to_string().as_bytes()].concat(),
        StoreLayout::Collections => [prefix, &height.to_be_bytes()].concat(),
    }
}
