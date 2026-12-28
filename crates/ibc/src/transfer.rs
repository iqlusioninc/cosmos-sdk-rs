//! ICS-20 wire identifiers, store keys and denomination traces.

mod data;
pub use data::PacketData;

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

/// A borrowed ICS-20 trace. The port/channel path excludes its final slash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trace<'a> {
    /// Pairs of port IDs and channel or client IDs.
    pub path: &'a str,
    /// Remainder after the last recognized pair. It can itself contain slashes.
    pub base: &'a str,
}

impl<'a> Trace<'a> {
    /// The pairs in wire order, without allocating a list.
    pub fn hops(self) -> impl Iterator<Item = (&'a str, &'a str)> {
        let mut parts = self.path.split('/');
        core::iter::from_fn(move || Some((parts.next()?, parts.next()?)))
    }
}

fn sequence(text: &str) -> bool {
    (1..=20).contains(&text.len())
        && text.as_bytes().iter().all(u8::is_ascii_digit)
        && text.parse::<u64>().is_ok()
}

/// Whether the channel ID has the canonical prefix and an unsigned sequence.
/// Leading zeroes are accepted within the 20 digit limit.
#[must_use]
pub fn is_valid_channel_id(id: &str) -> bool {
    id.strip_prefix("channel-").is_some_and(sequence)
}

/// Recognize the client identifiers used in ibc-go v10 transfer paths,
/// including the sentinel for the localhost client.
#[must_use]
pub fn is_valid_client_id(id: &str) -> bool {
    if id == "09-localhost" {
        return true;
    }
    let Some((name, number)) = id.rsplit_once('-') else {
        return false;
    };
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    name.starts_with(word)
        && name.ends_with(word)
        && name.chars().all(|c| word(c) || c == '-')
        && sequence(number)
}

impl crate::IbcGo {
    /// Split the full denomination using the configured ibc-go release.
    /// Identifier validation for a packet is a separate application step.
    #[must_use]
    pub fn parse_denom(self, raw: &str) -> Trace<'_> {
        let mut base = raw;
        let mut end = 0;
        while let Some((_, rest)) = base.split_once('/') {
            // Go checks the original component count. A second or later
            // hop can therefore consume the last two fields, leaving no base.
            let (id, after) = match rest.split_once('/') {
                Some(pair) => pair,
                None if end != 0 => (rest, ""),
                None => break,
            };
            if !(is_valid_channel_id(id) || self == Self::V10 && is_valid_client_id(id)) {
                break;
            }
            end = raw.len() - rest.len() + id.len();
            base = after;
        }
        Trace {
            path: &raw[..end],
            base,
        }
    }
}

/// Whether a classic ICS-20 packet is returning to its source chain.
/// Test the literal prefix, including both separators.
#[must_use]
pub fn receiver_chain_is_source(port: &str, channel: &str, denom: &str) -> bool {
    denom
        .strip_prefix(port)
        .and_then(|suffix| suffix.strip_prefix('/'))
        .and_then(|suffix| suffix.strip_prefix(channel))
        .is_some_and(|suffix| suffix.starts_with('/'))
}

/// Whether the classic ICS-20 sender is the source for this hop.
#[must_use]
pub fn sender_chain_is_source(port: &str, channel: &str, denom: &str) -> bool {
    !receiver_chain_is_source(port, channel, denom)
}
