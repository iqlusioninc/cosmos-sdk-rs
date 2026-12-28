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
