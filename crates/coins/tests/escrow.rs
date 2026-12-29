//! Compare the single-denomination total and raw KV bytes with ibc-go.
use cosmos_sdk_coins::escrow::{self, InvalidAmount};

#[test]
fn transfer_keeper_writes_and_deletes() -> Result<(), Box<dyn std::error::Error>> {
    let mut count = 0;
    for line in include_str!("fixtures/escrow.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [input, total, wire] = fields.as_slice() else {
            return Err("invalid fixture row".into());
        };
        let value = escrow::record(input)?;
        let mut encoded = String::from("0x");
        for byte in value.iter().flatten() {
            use std::fmt::Write as _;
            write!(&mut encoded, "{byte:02x}")?;
        }
        assert_eq!(encoded, *wire);
        assert_eq!(value.is_none(), *total == "0");
        assert_eq!(escrow::total(value.as_deref()).as_deref(), Ok(*total));
        count += 1;
    }
    assert_eq!(count, 5);
    Ok(())
}

#[test]
fn zero_lookup_and_entry_decoding_are_distinct() {
    assert_eq!(escrow::total(None).as_deref(), Ok("0"));
    assert_eq!(escrow::total(Some(&[])).as_deref(), Ok("0"));
    assert_eq!(escrow::decode_entry(&[]).as_deref(), Ok(""));
    assert!(escrow::total(Some(&[10, 4, b'1'])).is_err());
    assert!(escrow::decode_entry(&[10, 1, 0xff]).is_err());
}

#[test]
fn normalize_before_zero_deletion_and_reject_negative_or_malformed_input() {
    for zero in ["0", "-00", "+000"] {
        assert_eq!(escrow::record(zero), Ok(None));
    }
    assert_eq!(escrow::record("+00017"), Ok(Some(b"\x0a\x0217".to_vec())));
    assert_eq!(escrow::record("-17"), Err(InvalidAmount::Negative));
    for invalid in ["", "+", "-", "-+1", "1.0", "abc", "\n1", "1_0"] {
        assert_eq!(escrow::record(invalid), Err(InvalidAmount::Malformed));
    }
}

/// Replay must preserve any fields it cannot account for. Live keeper reads
/// may still accept those historical encodings.
#[test]
fn canonical_totals_check_the_entire_message() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_coins::escrow::canonical_total;
    for value in [None, Some(&[][..]), Some(&b"\x0a\x010"[..])] {
        assert!(canonical_total(value)?.is_zero());
    }
    for line in include_str!("fixtures/escrow.tsv").lines() {
        let input = line.split('\t').next().ok_or("amount")?;
        let value = escrow::record(input)?;
        assert_eq!(canonical_total(value.as_deref())?.to_string(), input);
    }
    for value in [
        &b"\x0a\x011\x10\x01"[..],
        b"\x0a\x012\x0a\x011",
        b"\x0a\x81\x001",
    ] {
        assert_eq!(escrow::total(Some(value)).as_deref(), Ok("1"));
        assert!(canonical_total(Some(value)).is_err());
    }
    for value in [&b"\x0a\x0201"[..], b"\x0a\x02-1", b"\x0a\x00", b"\x0a\x031"] {
        assert!(canonical_total(Some(value)).is_err());
    }
    Ok(())
}
