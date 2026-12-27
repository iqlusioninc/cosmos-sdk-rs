//! Staking keys shared by vote and reward processing. Each address field
//! includes its one-byte SDK length prefix.

use alloc::vec::Vec;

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
