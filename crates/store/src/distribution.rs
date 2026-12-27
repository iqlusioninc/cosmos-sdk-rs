//! Distribution store keys. All address fields include the SDK length byte.

use crate::address_key;
use alloc::vec::Vec;

/// Outstanding rewards of a validator.
pub const OUTSTANDING_REWARDS: u8 = 2;
/// Delegator's withdrawal address.
pub const WITHDRAW_ADDR: u8 = 3;
/// Starting period of a delegation.
pub const STARTING_INFO: u8 = 4;
/// Reward ratio for historical periods.
pub const HISTORICAL_REWARDS: u8 = 5;
/// Validator's current rewards.
pub const CURRENT_REWARDS: u8 = 6;
/// Validator's accumulated commission.
pub const ACCUMULATED_COMMISSION: u8 = 7;
/// Validator slash events.
pub const SLASH_EVENT: u8 = 8;

/// Starting info uses validator first, the opposite of a staking delegation.
#[must_use]
pub fn starting_info(validator_field: &[u8], delegator_field: &[u8]) -> Vec<u8> {
    [&[STARTING_INFO][..], validator_field, delegator_field].concat()
}

/// Historical reward periods use little-endian encoding.
#[must_use]
pub fn historical(validator_field: &[u8], period: u64) -> Vec<u8> {
    [
        &[HISTORICAL_REWARDS][..],
        validator_field,
        &period.to_le_bytes(),
    ]
    .concat()
}

/// Slash events for a validator at or after a height in lexicographic order.
#[must_use]
pub fn slash_height(validator_field: &[u8], height: u64) -> Vec<u8> {
    let mut prefix = address_key(SLASH_EVENT, validator_field);
    prefix.extend_from_slice(&height.to_be_bytes());
    prefix
}

/// Both the height and period of a slash event use big-endian encoding.
#[must_use]
pub fn slash_event(validator_field: &[u8], height: u64, period: u64) -> Vec<u8> {
    let mut key = slash_height(validator_field, height);
    key.extend_from_slice(&period.to_be_bytes());
    key
}
