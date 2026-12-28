//! x/auth account keys and the account-number index.

use alloc::vec::Vec;
use cosmos_sdk_version::{SdkVersion, StoreLayout};

use prost::Message;

const LEGACY_NUMBER: &[u8] = b"globalAccountNumber";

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
        StoreLayout::Legacy => LEGACY_NUMBER,
        StoreLayout::Collections => &[2],
    }
}

/// The allocated account number and the sequence write that reserves it.
/// Apply this write in the same cache as the new account and its index.
#[derive(Debug, PartialEq, Eq)]
pub struct Allocation {
    /// Number assigned to the new account.
    pub number: u64,
    /// Key in the auth store.
    pub key: &'static [u8],
    /// Encoded counter for the next allocation.
    pub value: Vec<u8>,
}

/// Failures when reading or decoding an account-number sequence.
#[derive(Debug)]
pub enum SequenceError<E> {
    /// The store could not be read. No fallback is safe in this case.
    Read(E),
    /// A present collections counter was not exactly eight bytes.
    InvalidNumber,
    /// The legacy protobuf wrapper was malformed.
    Legacy(prost::DecodeError),
}

/// Read the next number and prepare the keeper's single sequence write.
///
/// SDK v0.46 reads and writes a protobuf `UInt64Value`. The Celestia and
/// upstream collections keepers also read it when the modern key is absent
/// in historical states, but always write the modern key. Osmosis uses the
/// collections sequence directly. Keep reads lazy because they cost gas.
///
/// # Errors
///
/// Returns an error on a store failure or a malformed counter. A present
/// empty value is distinct from an absent key.
pub fn next_account_number<E>(
    sdk: SdkVersion,
    mut read: impl FnMut(&[u8]) -> Result<Option<Vec<u8>>, E>,
) -> Result<Allocation, SequenceError<E>> {
    let key = next_number_key(sdk);
    let current = read(key).map_err(SequenceError::Read)?;
    let number = match sdk.store_layout() {
        StoreLayout::Legacy => legacy_number(current.as_deref())?,
        StoreLayout::Collections => match current {
            Some(bytes) => {
                u64::from_be_bytes(bytes.try_into().map_err(|_| SequenceError::InvalidNumber)?)
            }
            None if sdk.has_account_number_fallback() => {
                let old = read(LEGACY_NUMBER).map_err(SequenceError::Read)?;
                legacy_number(old.as_deref())?
            }
            None => 0,
        },
    };
    // Match the Go keeper's uint64 addition, including the zero wrapper.
    let next = number.wrapping_add(1);
    let value = match sdk.store_layout() {
        StoreLayout::Legacy => next.encode_to_vec(),
        StoreLayout::Collections => next.to_be_bytes().to_vec(),
    };
    Ok(Allocation { number, key, value })
}

fn legacy_number<E>(bytes: Option<&[u8]>) -> Result<u64, SequenceError<E>> {
    u64::decode(bytes.unwrap_or_default()).map_err(SequenceError::Legacy)
}

/// One metered operation on an account or its number index.
#[derive(Debug, PartialEq, Eq)]
pub enum Write {
    /// Set the key without checking for an existing value.
    Set(Vec<u8>, Vec<u8>),
    /// Require a vacant key before writing. A collision terminates the
    /// update. Perform this check after applying any previous removal.
    Insert(Vec<u8>, Vec<u8>),
    /// Delete an old index reference.
    Remove(Vec<u8>),
}

/// Plan a keeper's account update in store order. The caller supplies the
/// encoded account and a lookup of its previous number by primary key.
/// Apply the operations in a single cache, stopping on the first error.
///
/// # Errors
///
/// Propagates errors reading or decoding the old record for a collections
/// keeper. The v0.46 keeper skips this read and overwrites both entries.
pub fn account_writes<E>(
    sdk: SdkVersion,
    address: Vec<u8>,
    number: u64,
    account: Vec<u8>,
    previous: impl FnOnce(&[u8]) -> Result<Option<u64>, E>,
) -> Result<Vec<Write>, E> {
    let primary = account_key(&address);
    let index = number_key(number);
    match sdk.store_layout() {
        StoreLayout::Legacy => Ok(alloc::vec![
            Write::Set(primary, account),
            Write::Set(index, address)
        ]),
        StoreLayout::Collections => {
            let mut writes = Vec::with_capacity(3);
            if let Some(old) = previous(&primary)? {
                // This removal is metered even when the number is unchanged.
                writes.push(Write::Remove(number_key(old)));
            }
            writes.push(Write::Insert(index, address));
            writes.push(Write::Set(primary, account));
            Ok(writes)
        }
    }
}

/// The two keys to delete, in order. A missing collections account has no
/// valid removal and returns `None`. The legacy keeper deletes both keys
/// using the supplied number, even when the stored number differs.
///
/// # Errors
///
/// Propagates errors reading or decoding the previous account.
pub fn removal_keys<E>(
    sdk: SdkVersion,
    address: &[u8],
    number: u64,
    previous: impl FnOnce(&[u8]) -> Result<Option<u64>, E>,
) -> Result<Option<[Vec<u8>; 2]>, E> {
    let primary = account_key(address);
    match sdk.store_layout() {
        StoreLayout::Legacy => Ok(Some([primary, number_key(number)])),
        StoreLayout::Collections => Ok(previous(&primary)?.map(|old| [number_key(old), primary])),
    }
}
