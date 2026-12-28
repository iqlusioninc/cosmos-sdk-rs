//! Shared encodings checked against Go's time package and SDK store keys.

use cosmos_sdk_types::time::{
    GO_ZERO_UNIX_SECONDS, SORTABLE_TIME_LEN, format_rfc3339, format_rfc3339_nano, go_time_string,
    parse_rfc3339_nano, parse_time_bytes, sortable, unix_nanos,
};

#[test]
fn sortable_keys_preserve_nanosecond_order_and_round_trip() {
    let instants = [
        (-62_167_219_200, 0),
        (GO_ZERO_UNIX_SECONDS, 0),
        (-1, 999_999_999),
        (0, 0),
        (0, 1),
        (1_709_251_199, 999_999_999),
        (1_798_380_001, 739_967_360),
        (253_402_300_799, 999_999_999),
    ];
    let keys = instants.map(|(seconds, nanos)| sortable(seconds, nanos));
    assert!(keys.is_sorted_by(|a, b| a < b));
    for (key, instant) in keys.iter().zip(instants) {
        assert_eq!(key.len(), SORTABLE_TIME_LEN);
        assert_eq!(parse_time_bytes(key.as_bytes()), Some(instant));
    }
    assert_eq!(keys[0], "0000-01-01T00:00:00.000000000");
    assert_eq!(keys[1], "0001-01-01T00:00:00.000000000");
    assert_eq!(keys[6], "2026-12-27T14:00:01.739967360");
}

#[test]
fn queue_key_and_event_share_the_instant() {
    let (seconds, nanos) = (1_798_380_001, 739_967_360);
    assert_eq!(format_rfc3339(seconds, nanos), "2026-12-27T14:00:01Z");
    let value = format_rfc3339_nano(seconds, nanos);
    assert_eq!(value, "2026-12-27T14:00:01.73996736Z");
    assert_eq!(parse_rfc3339_nano(value.as_bytes()), Some((seconds, nanos)));
    assert_eq!(
        go_time_string(seconds, nanos),
        "2026-12-27 14:00:01.73996736 +0000 UTC"
    );
    assert_eq!(format_rfc3339_nano(0, 0), "1970-01-01T00:00:00Z");
}

#[test]
fn normalizes_across_seconds_and_the_unix_epoch() {
    assert_eq!(unix_nanos(-1, 999_999_999), -1);
    assert_eq!(sortable(0, -1), "1969-12-31T23:59:59.999999999");
    assert_eq!(sortable(-1, 1_000_000_000), sortable(0, 0));
    assert_eq!(
        unix_nanos(i64::MAX, 999_999_999),
        (i128::from(i64::MAX) + 1) * 1_000_000_000 - 1
    );
    assert_eq!(
        unix_nanos(i64::MIN, 0),
        i128::from(i64::MIN) * 1_000_000_000
    );
}

#[test]
fn sorted_key_decoder_rejects_bad_calendar_dates_and_wrong_widths() {
    for key in [
        "1900-02-29T00:00:00.000000000",
        "2026-02-30T00:00:00.000000000",
        "2000-13-01T00:00:00.000000000",
        "2000-01-01T24:00:00.000000000",
        "2000-01-01T00:00:00.00000000",
        "2000-01-01T00:00:00.00000000Z",
        "2000-01-01T00:00:00.000000000Z",
        "2000-01-01T00:00:00.0000000x0",
    ] {
        assert_eq!(parse_time_bytes(key.as_bytes()), None, "{key}");
    }
    assert_eq!(
        parse_time_bytes(b"2000-02-29T00:00:00.000000000"),
        Some((951_782_400, 0))
    );
}

#[test]
fn rfc3339_layout_parser_accepts_the_go_variants() {
    assert_eq!(
        parse_rfc3339_nano(b"0001-01-01T0:00:00Z"),
        Some((GO_ZERO_UNIX_SECONDS, 0))
    );
    assert_eq!(
        parse_rfc3339_nano(b"2001-02-03T04:05:06.001-08:00"),
        Some((981_201_906, 1_000_000))
    );
    assert_eq!(
        parse_rfc3339_nano(b"1234-03-04T00:00:00,123456789999+24:60"),
        Some((-23_220_608_400, 123_456_789))
    );
    assert_eq!(parse_rfc3339_nano(b"2026-01-01T00:00:00+25:00"), None);
    assert_eq!(parse_rfc3339_nano(b"2026-01-01T00:00:00.00xZ"), None);
}

#[test]
fn sortable_time_accepts_go_hour_and_fraction_spellings() {
    let expected = Some((946_684_800, 6));
    for input in [
        "2000-01-01T0:00:00.000000006",
        "2000-01-01T00:00:00,000000006",
        "2000-01-01T0:00:00,000000006",
    ] {
        assert_eq!(parse_time_bytes(input.as_bytes()), expected, "{input}");
    }
}
