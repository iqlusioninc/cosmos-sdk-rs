//! Packet-forward middleware v8.2.0, v8.2.1-celestia and v10.6.0 on classic channels.

use alloc::{format, string::String, vec::Vec};
use cosmos_sdk_json::decode::{Kind, Value, check_valid};

mod ack;
mod metadata;
mod receive;
mod refund;
mod transfer;

pub use ack::AcknowledgementDisposition;
pub use cosmos_sdk_version::PacketForwardVersion;
pub use metadata::ForwardMetadata;
pub use receive::{Middleware, Receive, ValidationError};
pub use refund::{Refund, RefundAction, RefundOperation};
pub use transfer::{ForwardTransfer, InFlight};

const MAX_DURATION_FLOAT: f64 = 9_223_372_036_854_775_808.0;

/// Go's amd64 conversion for upstream numeric durations. Values outside
/// the int64 range, including NaN, convert to the minimum signed integer.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "duration conversion truncates towards zero after the range check"
)]
pub fn go_f64_to_i64(value: f64) -> i64 {
    if (-MAX_DURATION_FLOAT..MAX_DURATION_FLOAT).contains(&value) {
        value as i64
    } else {
        i64::MIN
    }
}

/// Look up the exact `forward` key as the receive middleware does before
/// decoding typed metadata. The last exact key must have a non-null value
/// and the entire memo must decode into a generic Go JSON object.
#[must_use]
pub fn forward_field(root: &Value) -> Option<&Value> {
    root.map_field("forward")
        .filter(|field| !matches!(field.kind, Kind::Null))
}

/// The next-hop memo, or a marshal error to surface only when the
/// transfer is sent. An absent memo is distinct from a present empty one.
pub type NextMemo<M = Vec<u8>> = Option<Result<M, String>>;

/// Check the stored counter before refunding the timed-out transfer.
/// Write the returned value into the replacement record only after the
/// retry succeeds. A missing record belongs to the transfer application.
///
/// # Errors
/// Returns the keeper's original diagnostic when there are no retries.
pub fn remaining_after_retry(
    remaining: i32,
    refund_channel: &str,
    refund_port: &str,
) -> Result<i32, String> {
    if remaining <= 0 {
        return Err(format!(
            "giving up on packet on channel ({refund_channel}) port ({refund_port}) after max retries"
        ));
    }
    Ok(remaining - 1)
}

/// Interpretation of the timeout and next fields in packet-forward metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoRules {
    /// v8.2.0 and v10.6.0 use ordered JSON objects.
    Upstream,
    /// Celestia v8.2.1 retains embedded bytes and checks numeric bounds.
    Fork,
}

impl MemoRules {
    /// Prepare the next field from the already forwarded packet's memo.
    /// Upstream decodes a concrete `JSONObject` here. Even JSON null goes
    /// through the marshaler. The fork sends the original bytes unchanged.
    ///
    /// # Errors
    /// Returns an upstream JSON decode error immediately. A marshal
    /// failure stays inside the returned memo until transfer construction.
    pub fn retry_next(self, memo: &[u8]) -> Result<NextMemo, String> {
        if memo.is_empty() {
            return Ok(None);
        }
        match self {
            Self::Upstream => {
                let value = cosmos_sdk_json::decode::parse(memo)?;
                Ok(Some(marshal_next(&value, memo)))
            }
            Self::Fork => Ok(Some(Ok(memo.to_vec()))),
        }
    }

    /// Error returned by the inner middleware. Preserve Go string bytes
    /// until the host serializes the acknowledgement. The Celestia fork
    /// emits the original cause in an event and returns a fixed error.
    #[must_use]
    pub fn error_message(self, cause: &[u8]) -> Vec<u8> {
        let detail = match self {
            Self::Upstream => cause,
            Self::Fork => b"forward failed",
        };
        [b"packet-forward-middleware error: ".as_slice(), detail].concat()
    }

    /// Select rules from the middleware release independently of the host.
    #[must_use]
    pub const fn for_release(version: PacketForwardVersion) -> Option<Self> {
        match version {
            PacketForwardVersion::UpstreamV6_1_2 => None,
            PacketForwardVersion::UpstreamV8_2_0 | PacketForwardVersion::UpstreamV10_6_0 => {
                Some(Self::Upstream)
            }
            PacketForwardVersion::CelestiaV8_2_1 => Some(Self::Fork),
        }
    }

    /// Parse a JSON duration into nanoseconds. The upstream rules use
    /// Go's amd64 result for out-of-range conversions.
    ///
    /// # Errors
    /// Returns the Go duration error for an invalid unit, number or type.
    pub fn duration(self, value: &Value) -> Result<i64, String> {
        match &value.kind {
            Kind::Number(text) => {
                let number = text
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .ok_or_else(|| {
                        format!(
                            "json: cannot unmarshal number {text} into Go value of type float64"
                        )
                    })?;
                if self == Self::Fork
                    && !(-MAX_DURATION_FLOAT..MAX_DURATION_FLOAT).contains(&number)
                {
                    return Err("invalid duration: number out of range".into());
                }
                Ok(go_f64_to_i64(number))
            }
            Kind::String(text) => cosmos_sdk_types::time::parse_duration(text),
            _ => Err("invalid duration".into()),
        }
    }

    /// Return the outgoing memo bytes for a decoded `ForwardMetadata.Next`
    /// field, or `None` for a null pointer. The caller applies application
    /// validation, including the fork's check that the bytes contain JSON.
    ///
    /// # Errors
    /// Returns the marshal error or an error for a span outside the memo.
    pub fn next_memo(self, value: &Value, source: &[u8]) -> Result<Option<Vec<u8>>, String> {
        match (self, &value.kind) {
            (_, Kind::Null) => Ok(None),
            (Self::Upstream, _) => marshal_next(value, source).map(Some),
            (Self::Fork, Kind::String(text)) => Ok(Some(text.as_bytes().to_vec())),
            (Self::Fork, _) => {
                let raw = source
                    .get(value.span.clone())
                    .ok_or("next value outside memo")?;
                Ok(Some(raw.to_vec()))
            }
        }
    }
}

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
/// Returns the Go marshal error for invalid embedded JSON, or an error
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
    check_valid(primitive).map_err(|err| {
        format!("json: error calling MarshalJSON for type *types.JSONObject: {err}")
    })?;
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
