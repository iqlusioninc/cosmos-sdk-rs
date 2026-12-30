//! Unix time and the Cosmos SDK UTC encodings.
//!
//! Store keys contain exactly nine digits after the decimal point for
//! years 0000 through 9999. RFC 3339 timestamps for events omit trailing
//! fractional zeros. The caller supplies the seconds and nanoseconds from
//! its own protobuf or header type.

use alloc::{format, string::String};

mod protobuf;
// Keep the SDK names for the fixed UTC layout used by keeper keys.
pub use go_compat_time::{
    FIXED_NANOS_LAYOUT as SORTABLE_TIME_FORMAT, FIXED_NANOS_LEN as SORTABLE_TIME_LEN,
    GO_ZERO_UNIX_SECONDS, format_fixed_nanos as sortable, format_rfc3339, format_rfc3339_nano,
    go_duration_string, go_time_string, parse_duration, parse_duration_bytes,
    parse_fixed_nanos as parse_time_bytes, parse_rfc3339_nano, split_unix_nanos, to_civil,
    unix_nanos,
};
pub use protobuf::{
    DurationError, TimestampError, duration_from_proto, duration_to_proto, validate_timestamp,
};

// jsonpb removes groups of three digits, preserving milliseconds,
// microseconds or nanoseconds as needed.
fn json_fraction(mut out: String, suffix: char) -> String {
    for zeros in ["000", "000", ".000"] {
        if out.ends_with(zeros) {
            out.truncate(out.len() - zeros.len());
        }
    }
    out.push(suffix);
    out
}

/// UTC timestamp text for Cosmos gogoproto JSON, without surrounding
/// quotes. Returns `None` for invalid nanoseconds. Like jsonpb, this accepts
/// extended years. Callers validating a protobuf timestamp should also
/// use [`validate_timestamp`] for the calendar range.
#[must_use]
pub fn format_json_timestamp(seconds: i64, nanos: i32) -> Option<String> {
    (0..1_000_000_000)
        .contains(&nanos)
        .then(|| json_fraction(sortable(seconds, nanos), 'Z'))
}

/// Duration text for Cosmos gogoproto JSON, without surrounding quotes.
/// Returns `None` when either component is out of bounds or their signs
/// disagree. A negative subsecond duration retains the minus sign.
#[must_use]
pub fn format_json_duration(seconds: i64, nanos: i32) -> Option<String> {
    protobuf::validate(seconds, nanos).ok()?;
    let sign = if seconds == 0 && nanos < 0 { "-" } else { "" };
    let out = format!("{sign}{seconds}.{:09}", nanos.unsigned_abs());
    Some(json_fraction(out, 's'))
}

/// Signed nanoseconds from `b` to `a` with the saturation of Go's
/// `a.Sub(b)`. Each instant is (Unix seconds, fractional nanoseconds).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the difference is clamped to the signed duration range"
)]
pub fn saturating_sub(a: (i64, i32), b: (i64, i32)) -> i64 {
    let delta = unix_nanos(a.0, a.1) - unix_nanos(b.0, b.1);
    delta.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}
