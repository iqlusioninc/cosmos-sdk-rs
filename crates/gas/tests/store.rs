//! Compare the ordered charges and the position of the underlying store read.

use cosmos_sdk_gas::{ChargeError, GasConfig, StoreCharge, TransactionGas};
use std::cell::RefCell;

#[test]
fn charges_match_the_go_store_wrapper() -> Result<(), String> {
    let mut count = 0;
    for line in include_str!("fixtures/store.tsv").lines() {
        let mut parts = line.split('\t');
        let config = match parts.next() {
            Some("kv") => GasConfig::kv(),
            Some("transient") => GasConfig::transient(),
            _ => return Err(line.to_owned()),
        };
        let op = parts.next().ok_or(line)?;
        let log = RefCell::new(Vec::new());
        let record = |step: StoreCharge| -> Result<(), String> {
            let cost = step.amount.ok_or(line)?;
            log.borrow_mut().push(format!("{}={cost}", step.descriptor));
            Ok(())
        };
        match op {
            "present" | "absent" => {
                let expected = (op == "present").then_some(b"abcdefgh".as_slice());
                let actual = config.read(
                    if expected.is_some() { 3 } else { 4 },
                    || {
                        log.borrow_mut().push("lookup".to_owned());
                        Ok(expected)
                    },
                    record,
                )?;
                assert_eq!(actual, expected);
            }
            "set" => config.write(3, 8, record)?,
            "empty" => config.write(3, 0, record)?,
            "has" => record(config.has())?,
            "delete" => record(config.delete())?,
            "scan" | "reverse" => {
                config.seek(Some((3, 8)), record)?;
                config.seek(Some((3, 8)), record)?;
            }
            "past" => config.seek(None, record)?,
            _ => return Err(line.to_owned()),
        }
        assert_eq!(
            log.into_inner().join(","),
            parts.next().ok_or(line)?,
            "{line}"
        );
        assert!(parts.next().is_none());
        count += 1;
    }
    assert_eq!(count, 18);
    Ok(())
}

#[test]
fn a_failed_flat_charge_prevents_the_read_and_a_failed_read_skips_byte_charges() {
    let config = GasConfig::kv();
    let mut meter = TransactionGas::new(999);
    let mut called = false;
    let outcome = config.read(
        4,
        || {
            called = true;
            Ok(None::<&[u8]>)
        },
        |c| meter.consume_store(c),
    );
    assert!(!called);
    assert!(outcome.is_err());
    assert_eq!(meter.first_out_of_gas(), Some(("ReadFlat", 1000)));

    let mut meter = TransactionGas::infinite();
    let lookup = || -> Result<Option<&[u8]>, &str> { Err("lookup failed") };
    let result = config.read(3, lookup, |c| {
        meter.consume_store(c).map_err(|_| "charge failed")
    });
    assert_eq!(result, Err("lookup failed"));
    assert_eq!(meter.consumed(), 1000);
}

#[test]
fn the_meter_stops_at_the_first_failing_charge() {
    let config = GasConfig::kv();
    for (limit, desc, used) in [
        (1999, "WriteFlat", 2000),
        (2000, "WritePerByte", 2090),
        (2090, "WritePerByte", 2330),
    ] {
        let mut meter = TransactionGas::new(limit);
        let result = config.write(3, 8, |c| meter.consume_store(c));
        assert!(matches!(
            result,
            Err(ChargeError::OutOfGas { first: true, .. })
        ));
        assert_eq!(meter.first_out_of_gas(), Some((desc, used)));
        assert_eq!(meter.consumed(), used);
    }
    let mut meter = TransactionGas::new(2330);
    assert_eq!(config.write(3, 8, |c| meter.consume_store(c)), Ok(()));
    assert_eq!(meter.remaining(), Some(0));

    let mut config = GasConfig::kv();
    config.write_cost_per_byte = u64::MAX;
    let mut meter = TransactionGas::infinite();
    assert_eq!(
        config.write(2, 0, |c| meter.consume_store(c)),
        Err(ChargeError::Overflow)
    );
    assert_eq!(meter.consumed(), 2000);
}
