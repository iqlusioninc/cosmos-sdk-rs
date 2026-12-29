//! Bank keys and the ordered mutations of a balance and its reverse index.
//! The caller provides the denomination's wire bytes and the address field,
//! including its one-byte length prefix.

use alloc::vec::Vec;
use cosmos_sdk_version::{SdkVersion, StoreLayout};

/// Supply by denomination.
pub const SUPPLY: u8 = 0;
/// Osmosis v33 signed supply offset. The v27 migration retired prefix 0x88.
pub const SUPPLY_OFFSET: u8 = 88;
/// Bank denomination metadata.
pub const DENOM_METADATA: u8 = 1;
/// Balances by address and denomination.
pub const BALANCES: u8 = 2;
/// Reverse index by denomination and address.
pub const DENOM_ADDRESS: u8 = 3;
/// Per-denomination send overrides in the bank store.
pub const SEND_ENABLED: u8 = 4;
/// Modern bank parameters. Legacy v0.46 uses the parameter subspace.
pub const PARAMS: &[u8] = &[5];

/// Protobuf `BoolValue` for an explicit send override. False is a present
/// empty value. Removing the key restores the default instead.
#[must_use]
pub const fn send_enabled_value(enabled: bool) -> &'static [u8] {
    if enabled { &[0x08, 1] } else { &[] }
}

/// Supply, metadata and send-enabled keys have a terminal denomination.
#[must_use]
pub fn denom_key(prefix: u8, denom: &[u8]) -> Vec<u8> {
    [&[prefix][..], denom].concat()
}

/// Prefix for all balances of an address.
#[must_use]
pub fn balance_prefix(address_field: &[u8]) -> Vec<u8> {
    crate::address_key(BALANCES, address_field)
}

/// Key of a balance in the primary map.
#[must_use]
pub fn balance_key(address_field: &[u8], denom: &[u8]) -> Vec<u8> {
    [&[BALANCES][..], address_field, denom].concat()
}

/// Key in the reverse index. The non-terminal denomination ends with zero.
#[must_use]
pub fn reverse_key(address_field: &[u8], denom: &[u8]) -> Vec<u8> {
    [&[DENOM_ADDRESS][..], denom, &[0], address_field].concat()
}

/// One operation in the keeper's metered call order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    /// Always set this key, including a reference with an empty value.
    Set(Vec<u8>, Vec<u8>),
    /// Read existence first and only set the key if absent (SDK v0.46).
    InsertIfMissing(Vec<u8>, Vec<u8>),
    /// Remove this key.
    Remove(Vec<u8>),
}

/// Reference a nonzero balance. Legacy genesis also uses this operation
/// independently of the ordinary balance write order.
#[must_use]
pub fn reference(version: SdkVersion, address_field: &[u8], denom: &[u8]) -> Write {
    let key = reverse_key(address_field, denom);
    match version.store_layout() {
        StoreLayout::Legacy => Write::InsertIfMissing(key, alloc::vec![0]),
        StoreLayout::Collections => Write::Set(key, Vec::new()),
    }
}

/// Ordered writes for one validated balance. Supply the serialized amount
/// for a nonzero balance and `None` for zero. Apply both in order and stop
/// on the first store error. The caller owns rollback and gas metering.
#[must_use]
pub fn balance_writes(
    version: SdkVersion,
    address_field: &[u8],
    denom: &[u8],
    amount: Option<Vec<u8>>,
) -> [Write; 2] {
    let key = balance_key(address_field, denom);
    let (primary, index) = match amount {
        Some(value) => (
            Write::Set(key, value),
            reference(version, address_field, denom),
        ),
        None => (
            Write::Remove(key),
            Write::Remove(reverse_key(address_field, denom)),
        ),
    };
    match version.store_layout() {
        StoreLayout::Legacy => [primary, index],
        StoreLayout::Collections => [index, primary],
    }
}
