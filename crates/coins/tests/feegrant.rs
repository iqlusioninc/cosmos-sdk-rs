//! Gas and acceptance captured from the applications' Go feegrant modules.
use cosmos_sdk_coins::feegrant::{all_message_types_allowed, period_denoms_covered};

#[test]
fn filters_and_subset_checks_match_the_go_modules() -> Result<(), String> {
    let mut filters = 0;
    let mut periods = 0;
    for line in include_str!("fixtures/feegrant.tsv").lines() {
        let columns: Vec<_> = line.split('\t').collect();
        match columns.as_slice() {
            ["filter", allowed, messages, limit, result, expected_gas] => {
                let limit = limit.parse::<u64>().map_err(|e| e.to_string())?;
                let mut consumed = 0;
                let decision = all_message_types_allowed(
                    allowed.split_terminator(','),
                    messages.split_terminator(','),
                    |charge, label| {
                        assert_eq!(label, "check msg");
                        consumed += charge;
                        if consumed > limit { Err(()) } else { Ok(()) }
                    },
                );
                let outcome = match decision {
                    Ok(true) => "allow",
                    Ok(false) => "deny",
                    Err(()) => "gas",
                };
                assert_eq!(outcome, *result, "{line}");
                assert_eq!(consumed.to_string(), *expected_gas, "{line}");
                filters += 1;
            }
            ["period", basic, period, covered] => {
                let denoms = |path: &str| {
                    path.chars()
                        .map(|code| format!("utoken{code}"))
                        .collect::<Vec<_>>()
                };
                let basic = denoms(basic);
                let period = denoms(period);
                let limit = (!basic.is_empty()).then(|| basic.iter().map(String::as_str));
                let ok = period_denoms_covered(limit, period.iter().map(String::as_str));
                assert_eq!(ok.to_string(), *covered, "{line}");
                periods += 1;
            }
            _ => return Err(format!("unexpected fixture row {line}")),
        }
    }
    assert_eq!(filters, 294);
    assert_eq!(periods, 64);
    Ok(())
}

#[test]
fn empty_names_are_charged_and_an_explicit_limit_is_distinct_from_nil() {
    let mut charged = 0;
    let allowed = all_message_types_allowed(["", "", "/x"], [""], |gas, _| {
        charged += gas;
        Ok::<_, ()>(())
    });
    assert_eq!(allowed, Ok(true));
    assert_eq!(charged, 40);
    assert!(!period_denoms_covered(Some(core::iter::empty()), ["aaa"]));
    assert!(period_denoms_covered(
        Some(["aaa", "bbb"].into_iter()),
        ["bbb"]
    ));
}
