//! Transaction-size and signature gas from x/auth/ante.
//!
//! Applications select the rate and public key at the point their
//! decorators read the parameters. Multisig traversal stays with the
//! application, which calls the leaf consumer in signer order.

use crate::Gas;
use cosmos_sdk_version::SdkVersion;

/// Charge the bytes of a transaction or one missing signature. Unlike
/// store byte costs, Go evaluates this product in wrapping uint64 arithmetic.
///
/// # Errors
///
/// Returns the meter error, including when the product is zero.
pub fn charge_size<E>(
    bytes: u64,
    cost_per_byte: Gas,
    consume: impl FnOnce(Gas, &'static str) -> Result<(), E>,
) -> Result<(), E> {
    consume(cost_per_byte.wrapping_mul(bytes), "txSize")
}

/// Size charged for an incomplete signature during simulation. Supply the
/// full Amino-encoded public key (including its prefix). For a multisig key
/// pass the auth parameter `TxSigLimit`, even if it is zero.
#[must_use]
pub fn simulated_signature_bytes(amino_key: &[u8], multisig_limit: Option<u64>) -> u64 {
    let key_len = amino_key.len() as u64;
    let prefix_len = u64::from((u64::BITS - key_len.leading_zeros()).max(1).div_ceil(7));
    // StdSignature has two tagged byte strings. The 64-byte placeholder
    // needs one length byte. The decorator adds six more bytes.
    let bytes = 1 + prefix_len + key_len + 1 + 1 + 64 + 6;
    bytes.wrapping_mul(multisig_limit.unwrap_or(1))
}

/// A public key charged by the default SDK signature gas consumer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Ed25519.
    Ed25519,
    /// secp256k1.
    Secp256k1,
    /// secp256r1 (P-256).
    Secp256r1,
}

/// Auth parameters used to charge one signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignatureCosts {
    /// `SigVerifyCostED25519`.
    pub ed25519: Gas,
    /// `SigVerifyCostSecp256k1`.
    pub secp256k1: Gas,
}

/// Failure of the gas consumer, before any signature verification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureError<E> {
    /// The meter failed while charging the selected key.
    Charge(E),
    /// This release rejects Ed25519 after consuming its gas.
    UnsupportedEd25519,
}

/// Apply the SDK default consumer for one leaf key. This only charges
/// the meter and enforces the key-type rule. It does not verify signatures.
///
/// # Errors
///
/// A meter error takes precedence over rejection of the public key.
pub fn charge_signature<E>(
    sdk: SdkVersion,
    key: Key,
    costs: SignatureCosts,
    consume: impl FnOnce(Gas, &'static str) -> Result<(), E>,
) -> Result<(), SignatureError<E>> {
    let (cost, label) = match key {
        Key::Ed25519 => (costs.ed25519, "ante verify: ed25519"),
        Key::Secp256k1 => (costs.secp256k1, "ante verify: secp256k1"),
        Key::Secp256r1 => (costs.secp256k1 / 2, "ante verify: secp256r1"),
    };
    consume(cost, label).map_err(SignatureError::Charge)?;
    if key == Key::Ed25519 && sdk != SdkVersion::UpstreamV0_53_9 {
        return Err(SignatureError::UnsupportedEd25519);
    }
    Ok(())
}
