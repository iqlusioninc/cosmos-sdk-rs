//! ICS-20 wire identifiers, store keys and denomination traces.

use alloc::{format, string::String, vec::Vec};
use sha2::{Digest as _, Sha256};

/// Default port ID.
pub const PORT_ID: &str = "transfer";
/// ICS-20 version.
pub const VERSION: &str = "ics20-1";
/// IBC denom prefix.
pub const DENOM_PREFIX: &str = "ibc";
/// Key of the bound port ID.
pub const PORT_KEY: &[u8] = &[0x01];
/// Prefix of denom traces.
pub const DENOM_TRACE_KEY: &[u8] = &[0x02];
/// Params key.
pub const PARAMS_KEY: &[u8] = b"params";
/// Prefix of total escrow amounts.
pub const KEY_TOTAL_ESCROW_PREFIX: &str = "totalEscrowForDenom";

/// `TotalEscrowForDenomKey`: `totalEscrowForDenom/<denom>`.
#[must_use]
pub fn total_escrow_for_denom_key(denom: &str) -> Vec<u8> {
    format!("{KEY_TOTAL_ESCROW_PREFIX}/{denom}").into_bytes()
}

/// `GetEscrowAddress`: `sha256("ics20-1" || 0x00 || "<port>/<channel>")[:20]`.
#[must_use]
pub fn escrow_address(port_id: &str, channel_id: &str) -> [u8; 20] {
    let mut h = Sha256::new();
    h.update(VERSION.as_bytes());
    h.update([0]);
    h.update(port_id.as_bytes());
    h.update(b"/");
    h.update(channel_id.as_bytes());
    let mut out = [0u8; 20];
    out.copy_from_slice(&h.finalize()[..20]);
    out
}

/// Combine an already-parsed ICS-20 trace path and base denomination.
#[must_use]
pub fn full_denom_path(path: &str, base: &str) -> String {
    if path.is_empty() {
        base.into()
    } else {
        format!("{path}/{base}")
    }
}

/// SHA-256 of the full trace path, including any slashes in the base denomination.
#[must_use]
pub fn denom_trace_hash(path: &str, base: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    if !path.is_empty() {
        h.update(path.as_bytes());
        h.update(b"/");
    }
    h.update(base.as_bytes());
    h.finalize().into()
}

/// The uppercase IBC voucher denomination or the unmodified local base.
#[must_use]
pub fn ibc_denom(path: &str, base: &str) -> String {
    if path.is_empty() {
        return base.into();
    }
    let hex = hex::encode_upper(denom_trace_hash(path, base));
    format!("{DENOM_PREFIX}/{hex}")
}
