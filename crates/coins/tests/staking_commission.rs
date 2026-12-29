//! Validator commission constraints and parameter reads from the SDK keepers.

use cosmos_sdk_coins::staking::{CommissionRates, commission_below_minimum};
use cosmos_sdk_math::LegacyDec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn matches_the_keeper_including_parameter_reads() -> Result<()> {
    for &sdk in SdkVersion::SUPPORTED {
        let cases = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/staking-commission-legacy.tsv")
        } else {
            include_str!("fixtures/staking-commission.tsv")
        };
        assert_eq!(cases.lines().count(), 22);
        for row in cases.lines() {
            let fields = row.split('\t').collect::<Vec<_>>();
            let [rate, max_rate, change, next, nanos, count, expected] = fields.as_slice() else {
                return Err(format!("bad commission row {row}").into());
            };
            let rates = CommissionRates {
                rate: &LegacyDec::from_str_go(rate)?,
                max_rate: &LegacyDec::from_str_go(max_rate)?,
                max_change_rate: &LegacyDec::from_str_go(change)?,
            };
            let mut reads = 0;
            let result = if *next == "-" {
                rates.validate().err().map(|e| e.to_string())
            } else {
                let proposed = LegacyDec::from_str_go(next)?;
                match rates.validate_new_rate(&proposed, nanos.parse()?) {
                    Err(error) => Some(error.to_string()),
                    Ok(()) => commission_below_minimum(sdk, &proposed, || {
                        reads += 1;
                        LegacyDec::from_str_go("0.04")
                    })?
                    .map(|min| {
                        format!(
                            "cannot set validator commission to less than minimum rate of {min}"
                        )
                    }),
                }
            };
            assert_eq!(reads, count.parse::<usize>()?, "{sdk:?} {row}");
            assert_eq!(
                result.as_deref().unwrap_or("<nil>"),
                *expected,
                "{sdk:?} {row}"
            );
        }
    }
    Ok(())
}

#[test]
fn legacy_second_read_supplies_the_error_and_propagates_store_failures() {
    let sdk = SdkVersion::Celestia(CelestiaSdk::V0_46);
    let mut reads = [Ok(LegacyDec::one()), Err("read")].into_iter();
    assert_eq!(
        commission_below_minimum(sdk, &LegacyDec::zero(), || reads
            .next()
            .unwrap_or(Err("extra"))),
        Err("read")
    );
    let mut reads = [LegacyDec::one(), LegacyDec::zero()].into_iter();
    assert_eq!(
        commission_below_minimum(sdk, &LegacyDec::zero(), || reads.next().ok_or("extra")),
        Ok(Some(LegacyDec::zero()))
    );
}

#[test]
fn only_the_modern_celestia_fork_sets_an_extra_cap() -> Result<()> {
    let caps = concat!(
        include_str!("fixtures/commission-caps.tsv"),
        include_str!("fixtures/commission-caps-upgrade.tsv")
    );
    assert_eq!(caps.lines().count(), 8);
    for &sdk in SdkVersion::SUPPORTED {
        let prefix = format!("{}@{}\t", sdk.module(), sdk.tag());
        let expected = caps.lines().find_map(|line| line.strip_prefix(&prefix));
        let actual = sdk
            .max_commission_rate_pct()
            .map(|n| LegacyDec::new_with_prec(i64::from(n), 2))
            .transpose()?;
        assert_eq!(
            actual,
            expected.map(LegacyDec::from_str_go).transpose()?,
            "{sdk:?}"
        );
    }
    Ok(())
}
