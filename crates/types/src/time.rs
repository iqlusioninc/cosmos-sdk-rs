//! Unix time and the Cosmos SDK UTC encodings.
//!
//! Store keys contain exactly nine digits after the decimal point for
//! years 0000 through 9999. RFC 3339 timestamps for events omit trailing
//! fractional zeros. The caller supplies the seconds and nanoseconds from
//! its own protobuf or header type.

use alloc::{format, string::String};
use core::fmt::Write as _;

mod protobuf;
pub use go_compat_time::{go_duration_string, parse_duration, parse_duration_bytes};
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

/// Go `sdk.SortableTimeFormat`.
pub const SORTABLE_TIME_FORMAT: &str = "2006-01-02T15:04:05.000000000";
/// Length of [`sortable`] output for years 0..=9999.
pub const SORTABLE_TIME_LEN: usize = 29;

const NANOS_PER_SEC: i128 = 1_000_000_000;

/// Unix seconds of Go's zero `time.Time`.
pub const GO_ZERO_UNIX_SECONDS: i64 = -62_135_596_800;

/// Nanoseconds since the Unix epoch. Keep the full signed range of
/// protobuf seconds and allow non-normalized fractional fields.
#[must_use]
pub fn unix_nanos(seconds: i64, nanos: i32) -> i128 {
    i128::from(seconds) * NANOS_PER_SEC + i128::from(nanos)
}

/// Inverse of [`unix_nanos`] after adding a signed duration. The fraction
/// always lies in `0..1_000_000_000`, even before the epoch. Return wide
/// seconds so the caller can check the range of its own wire type.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the positive remainder is less than one billion"
)]
pub const fn split_unix_nanos(total: i128) -> (i128, i32) {
    (
        total.div_euclid(NANOS_PER_SEC),
        total.rem_euclid(NANOS_PER_SEC) as i32,
    )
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

// Howard Hinnant's civil-date algorithms.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Hinnant's civil_from_days: month and day are small and never negative"
)]
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Broken-down UTC time: (year, month, day, hour, minute, second, nanos).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "keep Go Unix seconds wrapping after normalization, and seconds of day are below 86400"
)]
pub fn to_civil(seconds: i64, nanos: i32) -> (i64, u32, u32, u32, u32, u32, u32) {
    let (secs, nanos) = split_unix_nanos(unix_nanos(seconds, nanos));
    let secs = secs as i64;
    let nanos = nanos.cast_unsigned();
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400) as u32;
    let (y, m, d) = civil_from_days(days);
    (y, m, d, sod / 3600, (sod % 3600) / 60, sod % 60, nanos)
}

fn push_year(out: &mut String, y: i64) {
    // Go appendInt(b, year, 4).
    if y < 0 {
        out.push('-');
    }
    let _ = write!(out, "{:04}", y.unsigned_abs());
}

/// Go `sdk.FormatTimeBytes`: `t.UTC().Round(0).Format(SortableTimeFormat)`.
#[must_use]
pub fn sortable(seconds: i64, nanos: i32) -> String {
    let (y, mo, d, h, mi, s, ns) = to_civil(seconds, nanos);
    let mut out = String::with_capacity(SORTABLE_TIME_LEN);
    push_year(&mut out, y);
    let _ = write!(out, "-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{ns:09}");
    out
}

/// Go `time.Format(time.RFC3339Nano)` in UTC (trailing fractional zeros
/// trimmed, `Z` suffix): the `String`-free formatting used in events and
/// logs.
#[must_use]
pub fn format_rfc3339_nano(seconds: i64, nanos: i32) -> String {
    let (y, mo, d, h, mi, s, ns) = to_civil(seconds, nanos);
    let mut out = String::new();
    push_year(&mut out, y);
    let _ = write!(out, "-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}");
    if ns != 0 {
        let frac = format!("{ns:09}");
        out.push('.');
        out.push_str(frac.trim_end_matches('0'));
    }
    out.push('Z');
    out
}

/// Go `time.Time.String()` of a UTC time (`%v` / `%s`):
/// `2006-01-02 15:04:05.999999999 +0000 UTC`.
#[must_use]
pub fn go_time_string(seconds: i64, nanos: i32) -> String {
    let s = format_rfc3339_nano(seconds, nanos);
    let body = s.strip_suffix('Z').unwrap_or(&s).replacen('T', " ", 1);
    format!("{body} +0000 UTC")
}

fn digits(b: &[u8]) -> Option<u32> {
    if b.is_empty() || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    b.iter().try_fold(0u32, |acc, c| {
        acc.checked_mul(10)?.checked_add(u32::from(c - b'0'))
    })
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Go `sdk.ParseTimeBytes` (`time.Parse(SortableTimeFormat, …).UTC()`) for
/// four-digit years. Go accepts a single hour digit and a comma before
/// nanoseconds. [`sortable`] always emits two digits and a period.
#[must_use]
#[expect(
    clippy::many_single_char_names,
    reason = "one-letter names for the date and time fields, as in Go's time package"
)]
pub fn parse_time_bytes(b: &[u8]) -> Option<(i64, i32)> {
    if !(SORTABLE_TIME_LEN - 1..=SORTABLE_TIME_LEN).contains(&b.len())
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
    {
        return None;
    }
    // After the hour, the remaining :mm:ss.nnnnnnnnn has a fixed width.
    let (date_hour, tail) = b.split_at(b.len() - 16);
    if tail[0] != b':' || tail[3] != b':' || !matches!(tail[6], b'.' | b',') {
        return None;
    }
    let y = i64::from(digits(&b[0..4])?);
    let mo = digits(&b[5..7])?;
    let d = digits(&b[8..10])?;
    let h = digits(&date_hour[11..])?;
    let mi = digits(&tail[1..3])?;
    let s = digits(&tail[4..6])?;
    let ns = digits(&tail[7..])?;
    if !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) || h > 23 || mi > 59 || s > 59 {
        return None;
    }
    let secs = days_from_civil(y, mo, d) * 86_400
        + i64::from(h) * 3600
        + i64::from(mi) * 60
        + i64::from(s);
    Some((secs, i32::try_from(ns).ok()?))
}

/// Go `t.UTC().Format(time.RFC3339)` (no fractional seconds).
#[must_use]
pub fn format_rfc3339(seconds: i64, nanos: i32) -> String {
    let (y, mo, d, h, mi, s, _) = to_civil(seconds, nanos);
    let mut out = String::new();
    push_year(&mut out, y);
    let _ = write!(out, "-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z");
    out
}

/// Go `time.Parse(time.RFC3339Nano, s)` (Go 1.26 `time/format.go`): the
/// instant as `(t.Unix(), t.Nanosecond())`, `None` where Go errors.
///
/// `Parse` tries the strict `parseRFC3339` first and falls back to the
/// layout parser, which accepts everything the strict one does (with the
/// same result) and more: a one-digit hour, `,` as the fraction separator,
/// any number of fraction digits (truncated to nanoseconds), zone offsets
/// up to `24:60`. This is the layout parser for the chunks of
/// `2006-01-02T15:04:05.999999999Z07:00`.
#[must_use]
pub fn parse_rfc3339_nano(s: &[u8]) -> Option<(i64, i32)> {
    fn digit(v: &[u8], i: usize) -> bool {
        v.get(i).is_some_and(u8::is_ascii_digit)
    }
    // `getnum`: one or two digits (exactly two when `fixed`).
    fn getnum(v: &[u8], fixed: bool) -> Option<(i64, &[u8])> {
        if !digit(v, 0) {
            return None;
        }
        if !digit(v, 1) {
            return (!fixed).then(|| (i64::from(v[0] - b'0'), &v[1..]));
        }
        Some((
            i64::from(v[0] - b'0') * 10 + i64::from(v[1] - b'0'),
            &v[2..],
        ))
    }
    fn skip(v: &[u8], c: u8) -> Option<&[u8]> {
        (v.first() == Some(&c)).then(|| &v[1..])
    }
    let comma_or_period = |c: u8| c == b'.' || c == b',';
    // stdLongYear: four digits, the first a digit (`atoi` of all four).
    if s.len() < 4 || !s[..4].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year = s[..4]
        .iter()
        .fold(0i64, |a, c| a * 10 + i64::from(c - b'0'));
    let v = skip(&s[4..], b'-')?;
    let (month, v) = getnum(v, true)?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let v = skip(v, b'-')?;
    let (day, v) = getnum(v, true)?;
    let v = skip(v, b'T')?;
    let (hour, v) = getnum(v, false)?;
    if hour >= 24 {
        return None;
    }
    let v = skip(v, b':')?;
    let (min, v) = getnum(v, true)?;
    if min >= 60 {
        return None;
    }
    let v = skip(v, b':')?;
    let (sec, mut v) = getnum(v, true)?;
    if sec >= 60 {
        return None;
    }
    // stdFracSecond9: any number of digits after `.` or `,`;
    // `parseNanoseconds` reads at most nine.
    let mut nsec = 0i64;
    if v.len() >= 2 && comma_or_period(v[0]) && v[1].is_ascii_digit() {
        let mut i = 0;
        while i + 1 < v.len() && v[i + 1].is_ascii_digit() {
            i += 1;
        }
        let n = (1 + i).min(10);
        nsec = v[1..n]
            .iter()
            .fold(0i64, |a, c| a * 10 + i64::from(c - b'0'));
        for _ in 0..10 - n {
            nsec *= 10;
        }
        v = &v[1 + i..];
    }
    // stdISO8601ColonTZ.
    let mut offset = 0i64;
    if v.first() == Some(&b'Z') {
        v = &v[1..];
    } else {
        if v.len() < 6 || v[3] != b':' {
            return None;
        }
        let (hr, _) = getnum(&v[1..3], true)?;
        let (mm, _) = getnum(&v[4..6], true)?;
        if hr > 24 || mm > 60 {
            return None;
        }
        offset = (hr * 60 + mm) * 60;
        match v[0] {
            b'+' => {}
            b'-' => offset = -offset,
            _ => return None,
        }
        v = &v[6..];
    }
    if !v.is_empty() {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "month and day have at most two digits; day < 1 is checked on the i64 value"
    )]
    let (m, d) = (month as u32, day as u32);
    if day < 1 || d > days_in_month(year, m) {
        return None;
    }
    let secs = days_from_civil(year, m, d) * 86_400 + hour * 3600 + min * 60 + sec - offset;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "nsec is truncated to nanoseconds, so it is below 1e9"
    )]
    Some((secs, nsec as i32))
}
