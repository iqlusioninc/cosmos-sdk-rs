//! Compare the staking validator and SDK power conversions on every supported fork.
use cosmos_sdk_coins::staking::PowerReduction;
use cosmos_sdk_math::{Int, MathError};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn validator_power_matches_go() -> Result {
    let mut count = 0;
    for row in include_str!("fixtures/power.tsv").lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [units, value, status, potential, actual, tokens] = fields.as_slice() else {
            return Err("invalid voting power vector".into());
        };
        let reduction = PowerReduction {
            units: Int::parse(units)?,
        };
        let raw = Int::parse(value)?;
        assert_eq!(
            reduction.potential(&raw)?,
            potential.parse::<i64>()?,
            "{row}"
        );
        assert_eq!(
            reduction.consensus(&raw, *status == "3")?,
            actual.parse::<i64>()?,
            "{row}"
        );
        assert_eq!(
            reduction.tokens(value.parse()?)?,
            Int::parse(tokens)?,
            "{row}"
        );
        count += 1;
    }
    assert_eq!(count, 126);
    Ok(())
}

#[test]
fn inactive_validators_skip_the_narrowing_conversion() -> Result {
    let reduction = PowerReduction::default();
    let maximum = reduction.tokens(i64::MAX)?;
    let large = maximum.checked_add(&reduction.units)?;
    assert_eq!(reduction.potential(&maximum)?, i64::MAX);
    assert_eq!(reduction.consensus(&large, false)?, 0);
    assert_eq!(
        reduction.consensus(&large, true),
        Err(MathError::ConversionOutOfRange)
    );
    assert_eq!(reduction.potential(&Int::from_u64(1_999_999))?, 1);
    Ok(())
}
