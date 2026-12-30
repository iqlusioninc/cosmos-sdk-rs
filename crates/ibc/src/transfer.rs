//! ICS-20 wire identifiers, store keys and denomination traces.

mod data;
mod decode;
mod hash;
#[cfg(feature = "sdk-math")]
mod packet;
#[cfg(feature = "sdk-math")]
pub use packet::TransferError;
pub mod credit;
pub mod debit;
mod receive;
mod send;
mod validation;
pub mod voucher;
pub use data::PacketData;
pub use decode::{DecodedPacketData, PacketJsonError, decode_module_json};
pub use hash::{TraceHashError, VoucherError, parse_hex_hash, voucher_hash};
pub use receive::{ReceiveAction, ReceivedDenom};
pub use send::{SendAction, SendAmount};
pub use validation::DenomError;

use alloc::{format, string::String, vec::Vec};
use sha2::{Digest as _, Sha256};

/// Maximum ICS-20 recipient length in bytes.
pub const MAX_RECEIVER_BYTES: usize = 2048;
/// Maximum ICS-20 memo length in bytes, including forwarding instructions.
pub const MAX_MEMO_BYTES: usize = 32_768;

/// Errors in the common destination checks of v8 and v10 `MsgTransfer`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DestinationError {
    /// No non-whitespace recipient bytes.
    MissingReceiver,
    /// Recipient exceeds the wire limit.
    ReceiverTooLong,
    /// Memo exceeds the wire limit.
    MemoTooLong,
}

impl core::fmt::Display for DestinationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingReceiver => f.write_str("missing recipient address"),
            Self::ReceiverTooLong => write!(
                f,
                "recipient address must not exceed {MAX_RECEIVER_BYTES} bytes"
            ),
            Self::MemoTooLong => write!(f, "memo must not exceed {MAX_MEMO_BYTES} bytes"),
        }
    }
}

impl core::error::Error for DestinationError {}

/// Check the receiver and memo of an outgoing transfer using Go string bytes.
/// Address syntax is chain-specific. The sender and coin are checked by the caller.
///
/// # Errors
/// A blank receiver takes priority over the receiver length and then the memo
/// length. An invalid UTF-8 byte behaves as a non-space rune in Go's `TrimSpace`
/// and contributes exactly one byte to the length.
pub fn validate_destination(receiver: &[u8], memo: &[u8]) -> Result<(), DestinationError> {
    if core::str::from_utf8(receiver).is_ok_and(|s| s.trim().is_empty()) {
        return Err(DestinationError::MissingReceiver);
    }
    if receiver.len() > MAX_RECEIVER_BYTES {
        return Err(DestinationError::ReceiverTooLong);
    }
    if memo.len() > MAX_MEMO_BYTES {
        return Err(DestinationError::MemoTooLong);
    }
    Ok(())
}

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
    trace_hash(path, base.as_bytes())
}

fn trace_hash(path: &str, base: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    if !path.is_empty() {
        h.update(path.as_bytes());
        h.update(b"/");
    }
    h.update(base);
    h.finalize().into()
}

/// The uppercase IBC voucher denomination or the unmodified local base.
#[must_use]
pub fn ibc_denom(path: &str, base: &str) -> String {
    if path.is_empty() {
        return base.into();
    }
    voucher_name(&denom_trace_hash(path, base))
}

fn voucher_name(hash: &[u8; 32]) -> String {
    let hex = hex::encode_upper(hash);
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
    /// Local bank name of this trace using the path and base as UTF-8.
    #[must_use]
    pub fn bank_denom(self) -> String {
        ibc_denom(self.path, self.base)
    }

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
    crate::client::parse_identifier(id).is_ok()
}

impl crate::IbcGo {
    /// Split the full denomination using the configured ibc-go release.
    /// For packet validation use [`Self::validate_transfer_denom`].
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
    strip_source_prefix(port, channel, denom).is_some()
}

fn strip_source_prefix<'a>(port: &str, channel: &str, denom: &'a str) -> Option<&'a str> {
    denom
        .strip_prefix(port)?
        .strip_prefix('/')?
        .strip_prefix(channel)?
        .strip_prefix('/')
}

/// Whether the classic ICS-20 sender is the source for this hop.
#[must_use]
pub fn sender_chain_is_source(port: &str, channel: &str, denom: &str) -> bool {
    !receiver_chain_is_source(port, channel, denom)
}
