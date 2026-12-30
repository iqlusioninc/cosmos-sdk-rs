//! Go vectors for the three supported store implementations.

use cosmos_sdk_gas::{ChargeError, Gas, TransactionGas};

fn compare(data: &str) -> Result<usize, Box<dyn std::error::Error>> {
    let mut meter = TransactionGas::new(0);
    let mut next = 0;
    let mut count = 0;
    for line in data.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [
            limit,
            index,
            amount,
            expected,
            consumed,
            capped,
            remaining,
            exhausted,
            past,
        ] = fields.as_slice()
        else {
            return Err(line.into());
        };
        let limit = if *limit == "-" {
            None
        } else {
            Some(limit.parse()?)
        };
        let index: usize = index.parse()?;
        if index == 0 {
            meter = limit.map_or_else(TransactionGas::infinite, TransactionGas::new);
            next = 0;
        }
        assert_eq!(next, index);
        assert_eq!(meter.limit(), limit);
        let first = meter.first_out_of_gas().is_none();
        let result = match meter.consume(amount.parse()?, "step") {
            Ok(()) => "ok",
            Err(ChargeError::Overflow) => "overflow",
            Err(ChargeError::OutOfGas {
                limit,
                consumed,
                first: is_first,
            }) => {
                assert_eq!(Some(limit), meter.limit());
                assert_eq!(consumed, meter.consumed());
                assert_eq!(first, is_first);
                "limit"
            }
        };
        assert_eq!(result, *expected, "{line}");
        assert_eq!(meter.consumed(), consumed.parse::<Gas>()?, "{line}");
        assert_eq!(meter.consumed_to_limit(), capped.parse::<Gas>()?, "{line}");
        assert_eq!(
            meter.remaining().unwrap_or(Gas::MAX),
            remaining.parse::<Gas>()?,
            "{line}"
        );
        assert_eq!(meter.is_out_of_gas(), exhausted.parse::<bool>()?, "{line}");
        assert_eq!(meter.is_past_limit(), past.parse::<bool>()?, "{line}");
        next += 1;
        count += 1;
    }
    Ok(count)
}

#[test]
fn meter_matches_go() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(compare(include_str!("fixtures/transaction.tsv"))?, 23);
    if let Some(path) = std::env::var_os("COSMOS_GAS_MATRIX") {
        assert_eq!(compare(&std::fs::read_to_string(path)?)?, 2903);
    }
    Ok(())
}

#[test]
fn first_failed_charge_survives_a_later_overflow() -> Result<(), ChargeError> {
    let mut meter = TransactionGas::new(5);
    meter.consume(5, "equal")?;
    assert!(meter.is_out_of_gas());
    assert!(!meter.is_past_limit());
    assert!(meter.consume(1, "first").is_err());
    assert!(meter.consume(2, "later").is_err());
    assert_eq!(
        meter.consume(Gas::MAX, "overflow"),
        Err(ChargeError::Overflow)
    );
    assert_eq!(meter.first_out_of_gas(), Some(("first", 6)));
    meter.rewind_to_first_out_of_gas();
    assert_eq!(meter.consumed(), 6);
    assert_eq!(meter.consumed_to_limit(), 5);
    Ok(())
}

#[test]
fn unlimited_overflow_preserves_rust_replay_policy() -> Result<(), ChargeError> {
    let mut meter = TransactionGas::infinite_saturating();
    meter.consume(Gas::MAX, "first")?;
    assert_eq!(meter.consume(1, "overflow"), Err(ChargeError::Overflow));
    assert_eq!(meter.consumed(), Gas::MAX);
    assert_eq!(meter.remaining(), None);
    assert_eq!(meter.first_out_of_gas(), None);
    assert!(!meter.is_past_limit());
    assert!(!meter.is_out_of_gas());
    Ok(())
}

#[test]
fn deferred_charge_replaces_the_recovery_point_and_keeps_later_usage() {
    let mut meter = TransactionGas::new(10);
    assert_eq!(meter.charge_on_unwind(13, "early"), None);
    assert_eq!(meter.consumed(), 0);
    assert!(meter.consume(13, "read").is_err());
    assert!(meter.consume(1_000, "later").is_err());
    assert_eq!(meter.charge_on_unwind(13, "defer"), Some(26));
    assert_eq!(meter.first_out_of_gas(), Some(("defer", 26)));
    assert_eq!(meter.consumed(), 1_013);
    meter.rewind_to_first_out_of_gas();
    assert_eq!(meter.consumed(), 26);
    assert_eq!(meter.charge_on_unwind(7, "outer"), Some(33));
    assert_eq!(meter.consumed(), 33);
    assert_eq!(meter.first_out_of_gas(), Some(("outer", 33)));
    assert_eq!(meter.consumed_to_limit(), 10);
    assert_eq!(meter.charge_on_unwind(Gas::MAX, "large"), Some(Gas::MAX));
    assert_eq!(meter.consumed(), Gas::MAX);
    assert_eq!(meter.first_out_of_gas(), Some(("large", Gas::MAX)));
    assert!(meter.consume(0, "after").is_err());
    assert_eq!(meter.first_out_of_gas(), Some(("large", Gas::MAX)));
}

#[test]
fn deferred_charge_requires_a_limit_failure() {
    for mut meter in [TransactionGas::infinite(), TransactionGas::new(Gas::MAX)] {
        assert_eq!(meter.consume(Gas::MAX, "full"), Ok(()));
        assert_eq!(meter.charge_on_unwind(1, "early"), None);
        assert_eq!(meter.consume(1, "overflow"), Err(ChargeError::Overflow));
        assert_eq!(meter.charge_on_unwind(1, "overflowed"), None);
        assert_eq!(meter.first_out_of_gas(), None);
    }
}

// A replacement panic uses the failing total, even if a caller handled
// the first error and continued charging before entry to the defer.
#[test]
fn a_deferred_charge_rewinds_and_reports_its_own_failure() -> Result<(), ChargeError> {
    let mut meter = TransactionGas::new(5);
    meter.consume_deferred(5, "exact")?;
    assert!(meter.consume(2, "first").is_err());
    assert!(meter.consume(10, "late").is_err());
    let charged = meter.consume_deferred(3, "defer");
    assert_eq!(
        charged,
        Err(ChargeError::OutOfGas {
            limit: 5,
            consumed: 10,
            first: false
        })
    );
    assert_eq!(meter.first_out_of_gas(), Some(("defer", 10)));
    assert_eq!(meter.consumed(), 10);
    assert_eq!(meter.consumed_to_limit(), 5);
    assert_eq!(
        meter.consume_deferred(u64::MAX, "overflow"),
        Err(ChargeError::Overflow)
    );
    assert_eq!(meter.consumed(), u64::MAX);
    Ok(())
}
