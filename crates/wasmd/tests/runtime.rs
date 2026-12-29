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
            assert_eq!(meter.consumed(), after.parse::<u64>()?, "{line}");
            assert_eq!(failure, *end, "{line}");
        }
    }
    Ok(())
}

#[test]
fn child_queries_settle_once_even_on_failure() -> Result<(), Box<dyn std::error::Error>> {
    let rows = include_str!("fixtures/query.tsv");
    assert_eq!(rows.lines().count(), 13);
    for line in rows.lines() {
        let columns: Vec<_> = line.split('\t').collect();
        let [
            outer,
            prior,
            vm_limit,
            cost,
            reject,
            child_limit,
            consumed,
            status,
        ] = columns.as_slice()
        else {
            return Err(line.into());
        };
        let mut parent = TransactionGas::new(outer.parse()?);
        assert_eq!(parent.consume(prior.parse()?, "setup"), Ok(()));
        let child_limit: u64 = child_limit.parse()?;
        let cost: u64 = cost.parse()?;
        let reject: bool = reject.parse()?;
        let outcome = runtime::subquery(
            &mut parent,
            vm_limit.parse()?,
            |_, limit| {
                assert_eq!(limit, child_limit, "{line}");
                let mut child = TransactionGas::new(limit);
                let result = child.consume(cost, "plugin").map(|()| !reject);
                (result, child.consumed())
            },
            TransactionGas::consume,
        );
        let got = match outcome {
            Err(ChargeError::Overflow) => "overflow:contract sub-query",
            Err(ChargeError::OutOfGas { .. }) => {
                assert_eq!(
                    parent.first_out_of_gas(),
                    Some(("contract sub-query", parent.consumed()))
                );
                "out-of-gas:contract sub-query"
            }
            Ok(Err(ChargeError::OutOfGas { .. })) => "out-of-gas:plugin",
            Ok(Err(ChargeError::Overflow)) => return Err(line.into()),
            Ok(Ok(accepted)) => {
                assert_eq!(accepted, !reject);
                "ok"
            }
        };
        assert_eq!(got, *status, "{line}");
        assert_eq!(parent.consumed(), consumed.parse::<u64>()?, "{line}");
    }
    Ok(())
}

#[test]
fn response_bytes_use_internal_vm_gas_only() -> Result<(), Box<dyn std::error::Error>> {
    let rows = include_str!("fixtures/response.tsv");
    assert_eq!(rows.lines().count(), 14);
    for line in rows.lines() {
        let columns: Vec<_> = line.split('\t').collect();
        let [limit, used, _external, len, fits, after] = columns.as_slice() else {
            return Err(line.into());
        };
        let used: u64 = used.parse()?;
        let charge = runtime::response_gas(limit.parse()?, used, len.parse()?);
        assert_eq!(charge.is_some(), fits.parse::<bool>()?, "{line}");
        assert_eq!(charge.unwrap_or(used), after.parse::<u64>()?, "{line}");
    }
    Ok(())
}
