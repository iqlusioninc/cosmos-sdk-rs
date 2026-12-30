//! SDK bank send defaults, overrides and observable read order.

use cosmos_sdk_coins::bank::first_disabled;

#[test]
fn no_denominations_does_no_work() {
    let mut calls = 0;
    let result = first_disabled(
        &mut calls,
        [],
        |n| {
            *n += 1;
            Err(())
        },
        |n, _| {
            *n += 1;
            Err(())
        },
    );
    assert_eq!(result, Ok(None));
    assert_eq!(calls, 0);
}

#[test]
fn reads_one_default_then_stops_on_the_first_disabled_denom() {
    for (default, denied, reads) in [
        (true, "ucc", vec!["params", "uaa", "ubb", "ucc"]),
        (false, "ubb", vec!["params", "uaa", "ubb"]),
    ] {
        let mut calls = Vec::new();
        let result = first_disabled(
            &mut calls,
            ["uaa", "ubb", "ucc", "udd"],
            |c| {
                c.push("params");
                Ok(default)
            },
            |c, denom| {
                c.push(denom);
                match denom {
                    "uaa" => Ok(Some(true)),
                    "ubb" => Ok(None),
                    "ucc" => Ok(Some(false)),
                    _ => Err("read beyond first disabled"),
                }
            },
        );
        assert_eq!(result, Ok(Some(denied)));
        assert_eq!(calls, reads);
    }
}

#[test]
fn an_unavailable_read_never_substitutes_a_default() {
    let error = first_disabled(
        &mut (),
        ["uosmo"],
        |()| Err("params"),
        |(), _| Ok(Some(true)),
    );
    assert_eq!(error, Err("params"));
    let error = first_disabled(&mut (), ["uosmo"], |()| Ok(true), |(), _| Err("proof"));
    assert_eq!(error, Err("proof"));
    let allowed = first_disabled(
        &mut (),
        ["aab"],
        |()| Ok::<_, ()>(false),
        |(), _| Ok(Some(true)),
    );
    assert_eq!(allowed, Ok(None));
}

// Compare both the refused denomination and the exact order of charged
// Has and Get calls. Duplicated requests are separate keeper reads.
#[test]
fn send_settings_match_metered_go_reads() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_coins::bank::{SendParam, first_disabled_for};
    use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

    for &sdk in SdkVersion::SUPPORTED {
        let trace = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/send-legacy.tsv")
        } else {
            include_str!("fixtures/send.tsv")
        };
        assert_eq!(trace.lines().count(), 28);
        for row in trace.lines() {
            let [default, first, denoms, calls, expected] = row
                .split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| "bad send row")?;
            let fallback = default.parse::<bool>()?;
            let first = first.parse::<bool>()?;
            let entries = [("uaa", first), ("ucc", !first)];
            let mut log = String::new();
            let denied = first_disabled_for(
                sdk,
                &mut log,
                denoms.split_terminator(','),
                |log, param| {
                    match param {
                        SendParam::Default => log.push('G'),
                        SendParam::LegacyDenom(_) => log.push_str("GG"),
                    }
                    Ok::<_, std::convert::Infallible>(param.resolve(fallback, entries))
                },
                |log, denom| {
                    log.push('H');
                    let value = entries.iter().find(|e| e.0 == denom).map(|e| e.1);
                    if value.is_some() {
                        log.push('G');
                    }
                    Ok(value)
                },
            )?;
            assert_eq!(log, calls, "{sdk:?} {row}");
            assert_eq!(denied.unwrap_or("-"), expected, "{sdk:?} {row}");
        }
    }
    Ok(())
}

#[test]
fn legacy_lookup_keeps_the_first_override_and_stops_on_a_read_error() {
    use cosmos_sdk_coins::bank::{SendParam, first_disabled_for};
    use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
    let sdk = SdkVersion::Celestia(CelestiaSdk::V0_46);
    let mut reads = Vec::new();
    let result = first_disabled_for(
        sdk,
        &mut reads,
        ["uaa", "ubb", "ucc"],
        |log, param| {
            log.push(param);
            if param == SendParam::LegacyDenom("ubb") {
                return Err("params");
            }
            Ok(param.resolve(false, [("uaa", true), ("uaa", false)]))
        },
        |_, _| Err("unexpected override lookup"),
    );
    assert_eq!(result, Err("params"));
    assert_eq!(
        reads,
        [SendParam::LegacyDenom("uaa"), SendParam::LegacyDenom("ubb")]
    );
}
