//! The Go keepers recorded these writes with conformance/distribution.
//! A zero reference count in the input means the historical key is absent.
use cosmos_sdk_coins::distribution::{
    Period, PeriodError, ReferenceError, acquire_reference, release_reference, requires_history,
};
use cosmos_sdk_coins::{DecCoin, quo_truncate};
use cosmos_sdk_math::LegacyDec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn coins(amount: &str) -> Result<Vec<DecCoin>> {
    Ok(vec![DecCoin::new("uatom", LegacyDec::from_str_go(amount)?)])
}

fn compare(sdk: SdkVersion, row: &[&str]) -> Result<()> {
    let columns = match sdk {
        SdkVersion::Celestia(CelestiaSdk::V0_52_12) => 7,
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
        let increase = quo_truncate(&coins(row[1])?, &LegacyDec::new(row[2].parse()?))?;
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
    assert_eq!(compared, 250);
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
    assert_eq!(checks, 50);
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
