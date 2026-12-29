//! The pinned Go keepers call runtimeGasForContract and consumeRuntimeGas
//! independently so that a failed budget conversion can also test settlement.

use cosmos_sdk_gas::{ChargeError, TransactionGas};
use cosmos_sdk_wasmd::{
    Version,
    runtime::{self, LimitError},
};

#[test]
fn budgets_and_charges_match_the_two_keepers() -> Result<(), Box<dyn std::error::Error>> {
    for (version, rows) in [
        (
            Version::V0_54_12,
            include_str!("fixtures/runtime-v0.54.12.tsv"),
        ),
        (
            Version::V0_60_11,
            include_str!("fixtures/runtime-v0.60.11.tsv"),
        ),
    ] {
        assert_eq!(rows.lines().count(), 21);
        for line in rows.lines() {
            let columns: Vec<_> = line.split('\t').collect();
            let [infinite, limit, prior, used, budget, start, after, end] = columns.as_slice()
            else {
                return Err(line.into());
            };
            let mut meter = if infinite.parse()? {
                TransactionGas::infinite()
            } else {
                TransactionGas::new(limit.parse()?)
            };
            assert_eq!(meter.consume(prior.parse()?, "setup"), Ok(()));
            let result = runtime::budget(version, meter.limit(), meter.consumed());
            let (vm_limit, error) = match result {
                Ok(amount) => (amount, "ok".to_owned()),
                Err(LimitError::OutOfGas(label)) => (0, format!("out-of-gas:{label}")),
                Err(LimitError::GasOverflow(label)) => (0, format!("overflow:{label}")),
            };
            assert_eq!(budget.parse::<u64>()?, vm_limit, "{line}");
            assert_eq!(error, *start, "{line}");
            let charge = runtime::charge(used.parse()?, meter.remaining());
            let failure = match meter.consume(charge.sdk_gas, runtime::CONTRACT) {
                Err(ChargeError::Overflow) => format!("overflow:{}", runtime::CONTRACT),
                Err(ChargeError::OutOfGas { .. }) => format!("out-of-gas:{}", runtime::CONTRACT),
                Ok(()) if charge.at_limit => format!("out-of-gas:{}", runtime::AT_LIMIT),
                Ok(()) => "ok".to_owned(),
            };
            assert_eq!(meter.consumed(), after.parse()?, "{line}");
            assert_eq!(failure, *end, "{line}");
        }
    }
    Ok(())
}
