//! Point reads through the native bank keeper.

use cosmos_sdk_math::Int;
use cosmos_sdk_store::bank;

/// Read a balance using the length-prefixed address and raw denomination.
/// The caller supplies its metered store read and balance codec. A missing
/// key is zero. A present value, including empty bytes, goes to the codec.
///
/// # Errors
/// Propagate store and decoding errors unchanged.
pub fn get_balance<E>(
    address_field: &[u8],
    denom: &[u8],
    read: impl FnOnce(&[u8]) -> Result<Option<Vec<u8>>, E>,
    decode: impl FnOnce(&[u8]) -> Result<Int, E>,
) -> Result<Int, E> {
    read_amount(&bank::balance_key(address_field, denom), read, decode)
}

/// Read the unadjusted keeper supply. Mint, burn and native Wasm queries
/// use this path even on Osmosis. Use [`super::supply_of`] for the gRPC
/// query, which can also read a signed adjustment.
///
/// # Errors
/// Propagate store and decoding errors unchanged.
pub fn get_supply<E>(
    denom: &[u8],
    read: impl FnOnce(&[u8]) -> Result<Option<Vec<u8>>, E>,
    decode: impl FnOnce(&[u8]) -> Result<Int, E>,
) -> Result<Int, E> {
    read_amount(&bank::denom_key(bank::SUPPLY, denom), read, decode)
}

fn read_amount<E>(
    key: &[u8],
    read: impl FnOnce(&[u8]) -> Result<Option<Vec<u8>>, E>,
    decode: impl FnOnce(&[u8]) -> Result<Int, E>,
) -> Result<Int, E> {
    match read(key)? {
        None => Ok(Int::zero()),
        Some(raw) => decode(&raw),
    }
}
