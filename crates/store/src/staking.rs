//! Staking keys shared by vote and reward processing. An address field
//! includes its SDK length byte. A raw address omits that byte.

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

/// Bonded validator power by operator.
pub const LAST_VALIDATOR_POWER: u8 = 0x11;
/// Last total voting power.
pub const LAST_TOTAL_POWER: &[u8] = &[0x12];
/// Validator rank by potential consensus power.
pub const VALIDATORS_BY_POWER_INDEX: u8 = 0x23;
/// Reverse delegation index in collections-era SDKs.
pub const DELEGATION_BY_VAL_INDEX: u8 = 0x71;

/// Key of the last consensus power for an operator.
#[must_use]
pub fn last_validator_power(operator_field: &[u8]) -> Vec<u8> {
    crate::address_key(LAST_VALIDATOR_POWER, operator_field)
}

/// Rank a validator by big-endian consensus power. Keep the length byte
/// intact and complement each address byte so reverse iteration breaks
/// ties by ascending operator address. The caller supplies the SDK
/// length-prefixed field, as for the primary validator record.
#[must_use]
pub fn power_index(power: i64, operator_field: &[u8]) -> Vec<u8> {
    let mut key = Vec::with_capacity(9 + operator_field.len());
    key.push(VALIDATORS_BY_POWER_INDEX);
    key.extend_from_slice(&power.to_be_bytes());
    if let Some((len, address)) = operator_field.split_first() {
        key.push(*len);
        key.extend(address.iter().map(|byte| !byte));
    }
    key
}

/// Recover the operator from a trusted validator rank key. The SDK
/// skips the prefix, eight power bytes and a length byte.
#[must_use]
pub fn operator_from_power_index(key: &[u8]) -> Vec<u8> {
    key.get(10..)
        .unwrap_or_default()
        .iter()
        .map(|byte| !byte)
        .collect()
}

/// The terminal delegator address is raw in this index. This builder is
/// also used during migration from a layout without the reverse index.
#[must_use]
pub fn delegation_by_validator(validator_field: &[u8], delegator: &[u8]) -> Vec<u8> {
    [&[DELEGATION_BY_VAL_INDEX][..], validator_field, delegator].concat()
}

/// Keys affected by writing or deleting one delegation. The primary
/// record is always changed first. When present, the secondary record
/// stores an empty value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelegationKeys {
    /// Serialized delegation, ordered by delegator then validator.
    pub primary: Vec<u8>,
    /// Reverse lookup, absent on SDK v0.46.
    pub by_validator: Option<Vec<u8>>,
}

/// Supply both address fields with the length byte included.
#[must_use]
pub fn delegation_keys(
    layout: StoreLayout,
    delegator_field: &[u8],
    validator_field: &[u8],
) -> DelegationKeys {
    let by_validator = match layout {
        StoreLayout::Legacy => None,
        StoreLayout::Collections => Some(delegation_by_validator(
            validator_field,
            delegator_field.get(1..).unwrap_or_default(),
        )),
    };
    DelegationKeys {
        primary: delegation(delegator_field, validator_field),
        by_validator,
    }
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

/// Prefix for the SDK receiving-redelegation check. Both address fields
/// include their length byte. Any source under this prefix blocks a move.
#[must_use]
pub fn receiving_redelegations(delegator: &[u8], destination: &[u8]) -> Vec<u8> {
    redelegation_by_destination(delegator, &[], destination)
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
