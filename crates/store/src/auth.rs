//! x/auth account keys and the account-number index.

use alloc::vec::Vec;
use cosmos_sdk_version::{SdkVersion, StoreLayout};

/// Collections auth parameters. SDK v0.46 uses its x/params subspace.
pub const PARAMS: &[u8] = &[0];
/// Accounts use the entire suffix for the raw address.
pub const ACCOUNTS: u8 = 1;
/// Unique index of addresses by account number.
pub const ACCOUNT_BY_NUMBER: &[u8] = b"accountNumber";

/// Primary key of an account. The terminal address has no length byte.
#[must_use]
pub fn account_key(address: &[u8]) -> Vec<u8> {
    [&[ACCOUNTS][..], address].concat()
}

/// Address lookup by a big-endian account number. When updating an account
/// the SDK writes this index again even if the address did not change.
#[must_use]
pub fn number_key(number: u64) -> Vec<u8> {
    [ACCOUNT_BY_NUMBER, &number.to_be_bytes()].concat()
}

/// Key of the sequence allocating new account numbers. SDK v0.46 stores
/// a protobuf wrapper here and collections stores a big-endian integer.
#[must_use]
pub const fn next_number_key(sdk: SdkVersion) -> &'static [u8] {
    match sdk.store_layout() {
        StoreLayout::Legacy => b"globalAccountNumber",
        StoreLayout::Collections => &[2],
    }
}
