//! Packet-forward middleware v8.2.0 and v10.6.0 on classic channels.

use alloc::{format, string::String, vec::Vec};
use cosmos_sdk_json::decode::{Kind, Value, check_valid};

/// Keep the historical spelling used in address derivation and state.
pub const MODULE_NAME: &str = "packetfowardmiddleware";
/// Store for pending forwards, indexed by the outgoing packet.
pub const STORE_KEY: &str = MODULE_NAME;
/// Default duration of a forwarded transfer, ten minutes in nanoseconds.
pub const DEFAULT_FORWARD_TIMEOUT_NS: i64 = 600_000_000_000;

/// Marshal a packet-forward `JSONObject` from a decoded memo member.
///
/// Object keys retain their last occurrence order. Strings contain a
/// second JSON document, while other primitive forms retain the input
/// number literals. A missing or null `Next` pointer is handled by the
/// caller before invoking this method.
///
/// # Errors
/// Returns the Go scanner error for invalid embedded JSON, or an error
/// if the value's span is outside its original input.
pub fn marshal_next(value: &Value, source: &[u8]) -> Result<Vec<u8>, String> {
    let raw = source
        .get(value.span.clone())
        .ok_or("next value outside memo")?;
    if matches!(value.kind, Kind::Object(_)) {
        // If orderedmap cannot decode a number, JSONObject falls back
        // to the raw JSON primitive just as it does for arrays.
        if let Ok(text) = cosmos_sdk_json::marshal_ordered(value) {
            return Ok(text.into_bytes());
        }
    }
    let primitive = match &value.kind {
        Kind::String(text) => text.as_bytes(),
        Kind::Null => &[],
        _ => raw,
    };
    check_valid(primitive)?;
    Ok(cosmos_sdk_json::compact(primitive))
}

/// Raw intermediate account for the incoming local channel and original sender.
/// The application encodes these bytes with its own account prefix.
#[must_use]
pub fn receiver_address(channel: &[u8], original_sender: &[u8]) -> [u8; 20] {
    let digest =
        cosmos_sdk_types::address::hash(MODULE_NAME.as_bytes(), &[channel, b"/", original_sender]);
    let mut account = [0; 20];
    account.copy_from_slice(&digest[..20]);
    account
}

/// Locate the original packet when an outgoing packet is acknowledged or times out.
#[must_use]
pub fn refund_packet_key(channel_id: &str, port_id: &str, sequence: u64) -> Vec<u8> {
    format!("{channel_id}/{port_id}/{sequence}").into_bytes()
}

/// Resolve the forwarding memo against the application's configured defaults.
/// A nonpositive timeout falls back. An explicit zero retries disables retries.
#[must_use]
pub fn timeout_and_retries(
    timeout_ns: i64,
    retries: Option<u8>,
    default_timeout_ns: i64,
    default_retries: u8,
) -> (i64, u8) {
    let duration = if timeout_ns > 0 {
        timeout_ns
    } else {
        default_timeout_ns
    };
    (duration, retries.unwrap_or(default_retries))
}

/// Build the outgoing timestamp using the low 64 bits of Go's Unix nanoseconds.
/// Both conversions and the addition wrap at the unsigned packet boundary.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the keeper converts UnixNano() to uint64 before adding the duration"
)]
pub const fn timeout_timestamp(block_time_ns: i128, duration_ns: i64) -> u64 {
    (block_time_ns as u64).wrapping_add(duration_ns.cast_unsigned())
}
