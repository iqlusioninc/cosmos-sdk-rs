//! Required signers of an SDK transaction.

use alloc::{collections::BTreeSet, string::String, vec::Vec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Collect message signers in first occurrence order, then include the
/// explicit fee payer if the selected SDK considers it a new signer.
///
/// Pass each message's signer list in transaction order. Resolving this
/// iterator stops on the first error, before decoding the payer. The
/// application owns the account codec, including its chain prefix.
///
/// SDK v0.46 compares the original payer text against canonical account
/// spellings. Later versions decode it first, then compare the bytes.
/// With no payer, canonical account strings and the underlying bytes
/// identify the same distinct signers without invoking either codec.
///
/// # Errors
/// Returns the first message or account codec error in SDK evaluation order.
pub fn transaction_signers<E>(
    version: SdkVersion,
    messages: impl IntoIterator<Item = Result<Vec<Vec<u8>>, E>>,
    payer: &str,
    encode: impl Fn(&[u8]) -> Result<String, E>,
    decode: impl FnOnce(&str) -> Result<Vec<u8>, E>,
) -> Result<Vec<Vec<u8>>, E> {
    let text_keys = !payer.is_empty() && version == SdkVersion::Celestia(CelestiaSdk::V0_46);
    let mut seen = BTreeSet::new();
    let mut signers = Vec::new();
    for message in messages {
        for address in message? {
            let key = if text_keys {
                encode(&address)?.into_bytes()
            } else {
                address.clone()
            };
            if seen.insert(key) {
                signers.push(address);
            }
        }
    }
    if payer.is_empty() || (text_keys && seen.contains(payer.as_bytes())) {
        return Ok(signers);
    }
    let address = decode(payer)?;
    if text_keys || !seen.contains(&address) {
        signers.push(address);
    }
    Ok(signers)
}
