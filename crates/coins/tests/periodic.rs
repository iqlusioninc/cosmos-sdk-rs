//! `MsgCreatePeriodicVestingAccount` traces from `conformance/vesting/create`.
//! Each line includes the bank calls before the first error, or the
//! stored end and total for a successful transfer.

use cosmos_sdk_coins::vesting::{GrantCheck, GrantKind, PeriodicGrant};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn run_checks(checks: &[GrantCheck], flags: &str, trace: &mut String) -> Result {
    for check in checks {
        match check {
            GrantCheck::Blocked => {
                trace.push('B');
                if flags.contains('B') {
                    return Err("recipient is not allowed to receive funds".into());
                }
            }
            GrantCheck::Existing => {
                if flags.contains('X') {
                    return Err("account recipient already exists".into());
                }
            }
            GrantCheck::SendEnabled => {
                trace.push('E');
                if flags.contains('D') {
                    return Err("disabled".into());
                }
            }
        }
    }
    Ok(())
}

fn execute(
    sdk: SdkVersion,
    start: i64,
    periods: &[(i64, i64)],
    flags: &str,
    trace: &mut String,
) -> Result<String> {
    let mut total = 0;
    let grant = PeriodicGrant::for_message(sdk, start, periods.iter().copied(), |amount| {
        if amount == 0 {
            return Err("0utest");
        }
        total += amount;
        Ok(())
    })?;
    run_checks(grant.checks(), flags, trace)?;
    let end = grant.end_time()?;
    trace.push('S');
    Ok(format!("{end}/{total}"))
}

#[test]
fn periodic_matches_go_validation_order_and_persisted_grants() -> Result {
    for &sdk in SdkVersion::SUPPORTED {
        let table = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => {
                include_str!("fixtures/vesting-periodic-legacy.tsv")
            }
            SdkVersion::Celestia(_) => include_str!("fixtures/vesting-periodic-celestia.tsv"),
            SdkVersion::OsmosisV0_50_14V30 | SdkVersion::UpstreamV0_53_9 => {
                include_str!("fixtures/vesting-periodic-modern.tsv")
            }
        };
        assert_eq!(table.lines().count(), 38);
        for row in table.lines() {
            let [start, raw, flags, expected_trace, expected] = row
                .split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| "malformed periodic row")?;
            let mut periods = Vec::new();
            for pair in raw.split_terminator(',') {
                let (length, amount) = pair.split_once('/').ok_or("missing amount")?;
                periods.push((length.parse()?, amount.parse()?));
            }
            let mut trace = String::new();
            let actual = execute(sdk, start.parse()?, &periods, flags, &mut trace)
                .unwrap_or_else(|e| e.to_string());
            assert_eq!(actual, expected, "{sdk:?} {row}");
            assert_eq!(trace, expected_trace, "{sdk:?} {row}");
        }
    }
    Ok(())
}

fn create(kind: GrantKind, sdk: SdkVersion, flags: &str, trace: &mut String) -> Result<String> {
    run_checks(kind.checks(sdk)?, flags, trace)?;
    trace.push('S');
    let end = match kind {
        GrantKind::Permanent => 0,
        GrantKind::Timed | GrantKind::Periodic => 15,
    };
    Ok(format!("{end}/3"))
}

#[test]
fn recipient_checks_match_go_for_each_grant_kind() -> Result {
    for &sdk in SdkVersion::SUPPORTED {
        let table = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => {
                include_str!("fixtures/vesting-checks-legacy.tsv")
            }
            SdkVersion::Celestia(_) => include_str!("fixtures/vesting-checks-celestia.tsv"),
            SdkVersion::OsmosisV0_50_14V30 | SdkVersion::UpstreamV0_53_9 => {
                include_str!("fixtures/vesting-checks-modern.tsv")
            }
        };
        assert_eq!(table.lines().count(), 24);
        for row in table.lines() {
            let [name, flags, expected_trace, expected] = row
                .split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| "malformed keeper trace")?;
            let grant = match name {
                "timed" => GrantKind::Timed,
                "permanent" => GrantKind::Permanent,
                "periodic" => GrantKind::Periodic,
                _ => return Err("unknown grant kind".into()),
            };
            let mut trace = String::new();
            let outcome = create(grant, sdk, flags, &mut trace).unwrap_or_else(|e| e.to_string());
            assert_eq!(outcome, expected, "{sdk:?} {row}");
            assert_eq!(trace, expected_trace, "{sdk:?} {row}");
        }
    }
    Ok(())
}
