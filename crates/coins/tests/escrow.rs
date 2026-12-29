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
        assert_eq!(escrow::total(value.as_deref())?, *total);
        count += 1;
    }
    assert_eq!(count, 5);
    Ok(())
}

#[test]
fn zero_lookup_and_entry_decoding_are_distinct() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(escrow::total(None)?, "0");
    assert_eq!(escrow::total(Some(&[]))?, "0");
    assert_eq!(escrow::decode_entry(&[])?, "");
    assert!(escrow::total(Some(&[10, 4, b'1'])).is_err());
    assert!(escrow::decode_entry(&[10, 1, 0xff]).is_err());
    Ok(())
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
