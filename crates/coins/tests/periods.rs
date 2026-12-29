//! The Go keepers recorded these writes with conformance/distribution.
//! A zero reference count in the input means the historical key is absent.
use cosmos_sdk_coins::DecCoin;
use cosmos_sdk_coins::distribution::{
    Period, PeriodError, ReferenceError, acquire_reference, release_reference, requires_history,
};
use cosmos_sdk_coins::distribution::{PeriodIncrease, RewardBalance, period_increase};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn coins(amount: &str) -> Result<Vec<DecCoin>> {
    Ok(vec![DecCoin::new("uatom", LegacyDec::from_str_go(amount)?)])
}

fn compare(sdk: SdkVersion, row: &[&str]) -> Result<()> {
    let columns = match sdk {
        SdkVersion::Celestia(CelestiaSdk::V0_52_12 | CelestiaSdk::V0_53_11) => 7,
        SdkVersion::UpstreamV0_53_9 => 9,
        _ => 5,
    };
    let number = row[3].parse::<u64>()?;
    let period = Period::new(sdk, number);
    let refs = row[4].parse::<u32>()?;
    let mut writes = Vec::new();
    let mut ratio = String::new();
    let mut next = 0;
    let outcome = if refs == 0 && requires_history(sdk) {
        "missing"
    } else {
        let rewards = coins(row[1])?;
        let PeriodIncrease::PerToken(increase) =
            period_increase(&Int::from_i64(row[2].parse()?), &rewards)?
        else {
            return Err("expected a per-token increase".into());
        };
        let result = period.close(&coins(row[0])?, &increase, |old| {
            assert_eq!(old, number.wrapping_sub(1));
            let updated = release_reference(refs)?;
            writes.push(if updated.is_some() { "set05" } else { "del05" });
            Ok(())
        });
        match result {
            Ok(sum) => {
                assert_eq!(sum.len(), 1);
                assert_eq!(sum[0].denom, "uatom");
                ratio = sum[0].amount.to_string();
                next = period.next();
                writes.extend(["set05", "set06"]);
                "ok"
            }
            Err(PeriodError::Release(ReferenceError::Underflow) | PeriodError::Panic(_)) => "panic",
            Err(PeriodError::Recovered(_)) => "error",
            Err(PeriodError::Release(e)) => return Err(e.into()),
        }
    };
    assert_eq!(outcome, row[columns], "{sdk:?} {row:?}");
    assert_eq!(writes.join(","), row[columns + 1], "{sdk:?} {row:?}");
    assert_eq!(ratio, row[11]);
    assert_eq!(next.to_string(), row[12]);
    Ok(())
}

#[test]
fn go_period_updates_and_failures() -> Result<()> {
    let mut compared = 0;
    for line in include_str!("fixtures/periods.tsv").lines() {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 13);
        for sdk in SdkVersion::SUPPORTED {
            compare(*sdk, &row)?;
            compared += 1;
        }
    }
    assert_eq!(compared, 25 * SdkVersion::SUPPORTED.len());
    Ok(())
}

#[test]
fn release_errors_keep_the_previous_period_number() -> Result<()> {
    for sdk in SdkVersion::SUPPORTED {
        let period = Period::new(*sdk, 0);
        let result = period.close(&coins("2")?, &coins("1")?, Err);
        assert_eq!(result, Err(PeriodError::Release(u64::MAX)));
    }
    Ok(())
}

#[test]
fn acquiring_references_matches_after_delegation_modified() -> Result<()> {
    let mut checks = 0;
    for line in include_str!("fixtures/references.tsv").lines() {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 5);
        let refs = row[0].parse()?;
        for &sdk in SdkVersion::SUPPORTED {
            let col = if sdk == SdkVersion::UpstreamV0_53_9 {
                3
            } else {
                1
            };
            let (result, writes) = match acquire_reference(sdk, refs) {
                Ok(count) => (count.to_string(), "set05,set04"),
                Err(ReferenceError::TooMany) => ("panic".to_owned(), "-"),
                Err(error) => return Err(error.into()),
            };
            assert_eq!(result, row[col], "{sdk:?} count {refs}");
            assert_eq!(writes, row[col + 1], "{sdk:?} count {refs}");
            checks += 1;
        }
    }
    assert_eq!(checks, 5 * SdkVersion::SUPPORTED.len());
    Ok(())
}

#[test]
fn release_deletes_only_the_last_reference() {
    assert_eq!(release_reference(0), Err(ReferenceError::Underflow));
    assert_eq!(release_reference(1), Ok(None));
    for n in [2, 3, u32::MAX] {
        assert_eq!(release_reference(n), Ok(std::num::NonZeroU32::new(n - 1)));
    }
    assert_eq!(
        ReferenceError::TooMany.to_string(),
        "reference count should never exceed 2"
    );
    assert_eq!(
        ReferenceError::Underflow.to_string(),
        "cannot set negative reference count"
    );
}

#[test]
fn go_periods_with_no_validator_tokens() -> Result<()> {
    let mut cases = 0;
    for line in include_str!("fixtures/empty-validator.tsv").lines() {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 6);
        let current = if row[0].is_empty() {
            Vec::new()
        } else {
            coins(row[0])?
        };
        let PeriodIncrease::CommunityPool(transfer) = period_increase(&Int::zero(), &current)?
        else {
            return Err("expected a community pool transfer".into());
        };
        let next = transfer
            .balances(&coins("1.125")?, &coins("9.875")?)?
            .ok_or("negative outstanding")?;
        let display = |xs: &[DecCoin]| {
            xs.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        let mut transfer_writes = Vec::new();
        for balance in next {
            match balance {
                RewardBalance::CommunityPool(pool) => {
                    assert_eq!(display(&pool), row[1]);
                    transfer_writes.push("set00");
                }
                RewardBalance::Outstanding(left) => {
                    assert_eq!(display(&left), row[2]);
                    transfer_writes.push("set02");
                }
            }
        }
        for &sdk in SdkVersion::SUPPORTED {
            let period = Period::new(sdk, 9);
            let mut writes = transfer_writes.clone();
            let history = period
                .close(&coins("2.25")?, &[], |old| {
                    assert_eq!(old, 8);
                    writes.push("set05");
                    Ok::<_, ()>(())
                })
                .map_err(|_| "closing empty validator period")?;
            writes.extend(["set05", "set06"]);
            assert_eq!(history, coins(row[3])?);
            assert_eq!(period.next(), row[4].parse::<u64>()?);
            assert_eq!(writes.join(","), row[5]);
            cases += 1;
        }
    }
    assert_eq!(cases, 4 * SdkVersion::SUPPORTED.len());
    Ok(())
}

#[test]
fn empty_period_transfer_rejects_a_negative_balance() -> Result<()> {
    let current = coins("1")?;
    let PeriodIncrease::CommunityPool(transfer) = period_increase(&Int::zero(), &current)? else {
        return Err("expected a community pool transfer".into());
    };
    assert!(
        transfer
            .balances(&[], &coins("0.999999999999999999")?)?
            .is_none()
    );
    Ok(())
}
