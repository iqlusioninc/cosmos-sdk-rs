//! Go conversions for protobuf Timestamp and Duration fields.

use core::fmt;

const SECOND: i64 = 1_000_000_000;

/// Failures in gogoproto `DurationFromProto` validation order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DurationError {
    /// The duration exceeds protobuf's 10,000-year range.
    Seconds,
    /// The fractional part is at least one second in magnitude.
    Nanos,
    /// A nonzero fractional part and seconds have opposite signs.
    Signs,
    /// The protobuf duration is valid but cannot fit a Go `time.Duration`.
    Overflow,
}

impl fmt::Display for DurationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Seconds => "seconds out of range",
            Self::Nanos => "nanos out of range",
            Self::Signs => "seconds and nanos have different signs",
            Self::Overflow => "out of range for time.Duration",
        })
    }
}

impl core::error::Error for DurationError {}

// Protobuf JSON allows a wider range than time.Duration.
pub(super) fn validate(seconds: i64, nanos: i32) -> Result<(), DurationError> {
    if seconds.unsigned_abs() > 315_576_000_000 {
        return Err(DurationError::Seconds);
    }
    if nanos.unsigned_abs() >= 1_000_000_000 {
        return Err(DurationError::Nanos);
    }
    if (seconds < 0 && nanos > 0) || (seconds > 0 && nanos < 0) {
        return Err(DurationError::Signs);
    }
    Ok(())
}

/// Convert protobuf fields to Go's signed nanosecond count.
/// Callers enforce any additional requirement for a positive duration.
///
/// # Errors
/// Rejects invalid protobuf fields before checking arithmetic overflow.
pub fn duration_from_proto(seconds: i64, nanos: i32) -> Result<i64, DurationError> {
    validate(seconds, nanos)?;
    seconds
        .checked_mul(SECOND)
        .and_then(|whole| whole.checked_add(i64::from(nanos)))
        .ok_or(DurationError::Overflow)
}

/// Split Go nanoseconds into seconds and a signed subsecond remainder.
/// For example, minus one nanosecond is represented as (0, -1).
#[must_use]
pub const fn duration_to_proto(value: i64) -> (i64, i32) {
    (value / SECOND, (value % SECOND) as i32)
}

/// Failures in gogoproto `TimestampFromProto` validation order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimestampError {
    /// Earlier than the start of year 1 UTC.
    Before,
    /// At or beyond the start of year 10000 UTC.
    After,
    /// The subsecond value is negative or at least one second.
    Nanos,
}

impl fmt::Display for TimestampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Before => "before 0001-01-01",
            Self::After => "after 10000-01-01",
            Self::Nanos => "nanos not in range [0, 1e9)",
        })
    }
}

impl core::error::Error for TimestampError {}

/// Validate the original protobuf fields before any normalization.
/// Gogoproto checks seconds first, even when both fields are invalid.
/// Times before the Unix epoch still use nonnegative nanoseconds.
///
/// # Errors
///
/// Returns the first field outside the protobuf timestamp range.
pub fn validate_timestamp(seconds: i64, nanos: i32) -> Result<(), TimestampError> {
    if seconds < super::GO_ZERO_UNIX_SECONDS {
        return Err(TimestampError::Before);
    }
    if seconds >= 253_402_300_800 {
        return Err(TimestampError::After);
    }
    if !(0..1_000_000_000).contains(&nanos) {
        return Err(TimestampError::Nanos);
    }
    Ok(())
}
