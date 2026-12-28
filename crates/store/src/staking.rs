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

/// Unbonding delegations by delegator, then validator.
pub const UNBONDING_DELEGATION: u8 = 0x32;
/// Unbonding delegations by validator, then delegator.
pub const UNBONDING_DELEGATION_BY_VAL_INDEX: u8 = 0x33;
/// Redelegations by delegator, source and destination.
pub const REDELEGATION: u8 = 0x34;
/// Redelegations by source validator.
pub const REDELEGATION_BY_VAL_SRC_INDEX: u8 = 0x35;
/// Redelegations by destination validator.
pub const REDELEGATION_BY_VAL_DST_INDEX: u8 = 0x36;
/// Index of the operation associated with an unbonding ID.
pub const UNBONDING_INDEX: u8 = 0x38;
/// Unbonding delegation queue, ordered by SDK time.
pub const UNBONDING_QUEUE: u8 = 0x41;
/// Redelegation queue, ordered by SDK time.
pub const REDELEGATION_QUEUE: u8 = 0x42;
/// Parameters in the staking store after migration from x/params.
pub const PARAMS: &[u8] = &[0x51];

/// Primary unbonding delegation key.
#[must_use]
pub fn unbonding(delegator: &[u8], validator: &[u8]) -> Vec<u8> {
    [&[UNBONDING_DELEGATION][..], delegator, validator].concat()
}

/// Secondary unbonding index with an empty value.
#[must_use]
pub fn unbonding_by_validator(delegator: &[u8], validator: &[u8]) -> Vec<u8> {
    [
        &[UNBONDING_DELEGATION_BY_VAL_INDEX][..],
        validator,
        delegator,
    ]
    .concat()
}

/// Primary redelegation key.
#[must_use]
pub fn redelegation(delegator: &[u8], source: &[u8], destination: &[u8]) -> Vec<u8> {
    [&[REDELEGATION][..], delegator, source, destination].concat()
}

/// Secondary index ordered by source, delegator, destination.
#[must_use]
pub fn redelegation_by_source(delegator: &[u8], source: &[u8], destination: &[u8]) -> Vec<u8> {
    [
        &[REDELEGATION_BY_VAL_SRC_INDEX][..],
        source,
        delegator,
        destination,
    ]
    .concat()
}

/// Secondary index ordered by destination, delegator, source.
#[must_use]
pub fn redelegation_by_destination(delegator: &[u8], source: &[u8], destination: &[u8]) -> Vec<u8> {
    [
        &[REDELEGATION_BY_VAL_DST_INDEX][..],
        destination,
        delegator,
        source,
    ]
    .concat()
}

/// SDK unbonding operation index. The operation type has a separate key.
#[must_use]
pub fn unbonding_index(id: u64) -> Vec<u8> {
    [&[UNBONDING_INDEX][..], &id.to_be_bytes()].concat()
}

/// Unbonding queue key from SDK UTC time bytes with nine fractional digits.
#[must_use]
pub fn unbonding_queue(time: &[u8]) -> Vec<u8> {
    [&[UNBONDING_QUEUE][..], time].concat()
}

/// Redelegation queue key in the same time format as the unbonding queue.
#[must_use]
pub fn redelegation_queue(time: &[u8]) -> Vec<u8> {
    [&[REDELEGATION_QUEUE][..], time].concat()
}

/// Drain mature unbonding or redelegation entries in SDK processing order.
/// The adapter supplies (completion time in Unix nanoseconds, hold count).
/// Entries at the block time are due. Only positive counts block completion.
///
/// This compacts once and preserves the order of entries that remain. Consume
/// the iterator completely before saving the record. On a keeper error the
/// caller must discard the partially drained record.
pub fn mature_entries<T>(
    entries: &mut Vec<T>,
    now_nanos: i128,
    timing: impl Fn(&T) -> (i128, i64),
) -> impl Iterator<Item = T> {
    entries.extract_if(.., move |entry| {
        let (completion_nanos, holds) = timing(entry);
        completion_nanos <= now_nanos && holds <= 0
    })
}
