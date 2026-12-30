//! Reference vectors from both pinned wasmd message dispatchers.

use cosmos_sdk_wasmd::{
    errors::{self, CODESPACE, EXECUTE_FAILED},
    submessage::{Action, ReplyError, ReplyOn},
};

#[test]
fn decisions_and_error_text_match_both_go_keepers() -> Result<(), String> {
    let cases = include_str!("fixtures/replies.tsv");
    assert_eq!(cases.lines().count(), 20);
    for case in cases.lines() {
        let mut fields = case.split('\t');
        let mode = match fields.next() {
            Some("never") => ReplyOn::Never,
            Some("success") => ReplyOn::Success,
            Some("error") => ReplyOn::Error,
            Some("always") => ReplyOn::Always,
            _ => return Err(case.to_owned()),
        };
        let result = match fields.next() {
            Some("success") => Ok(17),
            Some("execution") => Err(ReplyError::Deterministic(
                errors::log(EXECUTE_FAILED, "rejected").ok_or("unknown wasm error")?,
            )),
            Some("ordinary" | "reply") => Err(ReplyError::Redacted {
                codespace: CODESPACE,
                code: EXECUTE_FAILED,
            }),
            Some("unknown") => Err(ReplyError::Redacted {
                codespace: "undefined",
                code: 1,
            }),
            _ => return Err(case.to_owned()),
        };
        let success = result.is_ok();
        let action = mode.after(result);
        assert_eq!(action.commits(), success);
        assert_eq!(
            fields.next(),
            Some(if action.commits() { "1" } else { "0" }),
            "{case}"
        );
        let (name, text) = match action {
            Action::Continue => ("continue", String::from("-")),
            Action::Abort(_) => ("abort", String::from("-")),
            Action::Reply(Ok(value)) => {
                assert_eq!(value, 17);
                ("success", String::from("-"))
            }
            Action::Reply(Err(err)) => ("error", err.into_text()),
        };
        assert_eq!(fields.next(), Some(name), "{case}");
        assert_eq!(fields.next(), Some(text.as_str()), "{case}");
        assert!(fields.next().is_none());
    }
    Ok(())
}

// The dispatcher distinguishes a limited submessage from one that
// borrows the parent's meter, even at an exact boundary.
#[test]
fn gas_selection_and_settlement_match_both_dispatchers() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_wasmd::submessage::{ChildExit, LimitedGas};
    let cases = include_str!("fixtures/submessage-gas.tsv");
    assert_eq!(cases.lines().count(), 52);
    for row in cases.lines() {
        let columns = row.split('\t').collect::<Vec<_>>();
        let [
            parent,
            prior,
            requested,
            mode,
            isolated,
            spent,
            charged,
            label,
            status,
        ] = columns.as_slice()
        else {
            return Err(row.into());
        };
        let option = |s: &str| (s != "-").then(|| s.parse::<u64>()).transpose();
        let prior = prior.parse()?;
        let parent = option(parent)?;
        let used = spent.parse::<u64>()?;
        let expected = charged.parse::<u64>()?;
        let selected = LimitedGas::select(parent, prior, option(requested)?);
        assert_eq!(selected.is_some(), isolated.parse::<bool>()?, "{row}");
        if let Some(limit) = selected {
            assert_eq!(Some(limit.units()), option(requested)?, "{row}");
            let exhausted = used > limit.units() || *mode == "early";
            assert_eq!(limit.charge(used, exhausted), (expected, *label), "{row}");
            let exit = if exhausted {
                ChildExit::OutOfGas
            } else if *mode == "panic" {
                ChildExit::Panicked
            } else {
                ChildExit::Returned
            };
            let mut bills = Vec::new();
            limit
                .settle(used, exit, |units, label| {
                    bills.push((units, label));
                    Ok(())
                })
                .map_err(|e| format!("{row}: {e:?}"))?;
            assert_eq!(bills, [(expected, *label)], "{row}");
            let outcome = if exhausted { "error" } else { *mode };
            assert_eq!(outcome, *status, "{row}");
        } else {
            assert_eq!(expected, used, "{row}");
            assert_eq!(*label, "direct", "{row}");
            let outcome = if *mode == "early" || parent.is_some_and(|n| prior + used > n) {
                "exhausted"
            } else {
                *mode
            };
            assert_eq!(outcome, *status, "{row}");
        }
    }
    Ok(())
}

// Ordinary keeper errors may have recovered a gas panic internally. The
// dispatcher then settles the raw child usage against the parent.
#[test]
fn recovered_child_gas_matches_both_dispatchers() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_gas::TransactionGas;
    use cosmos_sdk_wasmd::submessage::{ChildExit, LimitedGas};

    let rows = include_str!("fixtures/submessage-recovered.tsv");
    assert_eq!(rows.lines().count(), 9);
    for row in rows.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        let [
            case,
            parent,
            prior,
            cap,
            isolated,
            child,
            raw,
            charged,
            raw_delta,
            charged_delta,
            descriptor,
            status,
        ] = fields.as_slice()
        else {
            return Err(row.into());
        };
        let option = |s: &str| (s != "-").then(|| s.parse::<u64>()).transpose();
        let mut meter = option(parent)?.map_or_else(TransactionGas::infinite, TransactionGas::new);
        let prior = prior.parse::<u64>()?;
        meter
            .consume(prior, "prior")
            .map_err(|e| format!("{e:?}"))?;
        let limit = LimitedGas::select(meter.limit(), meter.consumed(), option(cap)?);
        assert_eq!(limit.is_some(), isolated.parse::<bool>()?, "{case}");
        let mut label = "direct";
        let used = child.parse::<u64>()?;
        let exhausted = if let Some(limit) = limit {
            limit
                .settle(used, ChildExit::Returned, |units, description| {
                    label = description;
                    meter.consume_deferred(units, description)
                })
                .is_err()
        } else {
            // The child catches its own panic on the borrowed meter.
            let _ = meter.consume(used, label);
            false
        };
        assert_eq!(
            *status,
            if exhausted { "exhausted" } else { "error" },
            "{case}"
        );
        assert_eq!(label, *descriptor, "{case}");
        assert_eq!(meter.consumed(), raw.parse::<u64>()?, "{case}");
        assert_eq!(meter.consumed_to_limit(), charged.parse::<u64>()?, "{case}");
        assert_eq!(
            meter.consumed() - prior,
            raw_delta.parse::<u64>()?,
            "{case}"
        );
        assert_eq!(
            meter.consumed_to_limit() - prior,
            charged_delta.parse::<u64>()?,
            "{case}"
        );
        if exhausted {
            assert_eq!(
                meter.first_out_of_gas(),
                Some((label, meter.consumed())),
                "{case}"
            );
        }
    }
    Ok(())
}

#[test]
fn no_second_recovery_while_rethrowing_a_child_panic() -> Result<(), &'static str> {
    use cosmos_sdk_gas::{ChargeError, TransactionGas};
    use cosmos_sdk_wasmd::submessage::{ChildExit, LimitedGas};
    let limit = LimitedGas::select(Some(5), 0, Some(3)).ok_or("missing child limit")?;
    let mut parent = TransactionGas::new(5);
    let error = limit.settle(6, ChildExit::Panicked, |units, label| {
        parent.consume_deferred(units, label)
    });
    assert!(matches!(
        error,
        Err(ChargeError::OutOfGas { consumed: 6, .. })
    ));
    assert_eq!(
        parent.first_out_of_gas(),
        Some(("From limited Sub-Message", 6))
    );
    Ok(())
}
