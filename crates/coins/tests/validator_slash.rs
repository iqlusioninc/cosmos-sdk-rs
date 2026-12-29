//! Power conversion, stake caps and effective fractions observed in Slash.
use cosmos_sdk_coins::staking::{BondStatus, PowerReduction, validator_slash};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn validator_burn_matches_the_sdk_keepers() -> Result<(), Box<dyn std::error::Error>> {
    let reduction = PowerReduction::default();
    for &sdk in SdkVersion::SUPPORTED {
        let legacy = sdk == SdkVersion::Celestia(CelestiaSdk::V0_46);
        let rows = if legacy {
            include_str!("fixtures/validator-slash-legacy.tsv")
        } else {
            include_str!("fixtures/validator-slash.tsv")
        };
        assert_eq!(rows.lines().count(), 24);
        for row in rows.lines() {
            let columns: Vec<_> = row.split('\t').collect();
            let [status, tokens, power, factor, burned, hook, pool] = columns.as_slice() else {
                return Err(row.into());
            };
            let status = BondStatus::from_i32(status.parse()?);
            let tokens = Int::unmarshal(tokens.as_bytes())?;
            let target =
                reduction.slash_target(power.parse()?, &LegacyDec::from_str_go(factor)?)?;
            let plan = validator_slash(sdk, target, &tokens)?;
            assert_eq!(plan.is_some(), legacy || *burned != "0", "{sdk:?} {row}");
            let (burn, fraction) = plan.map_or((Int::zero(), None), |p| (p.burn, p.fraction));
            assert_eq!(burn.to_string(), *burned, "{row}");
            assert_eq!(
                fraction.map(|v| v.to_string()).unwrap_or_default(),
                *hook,
                "{row}"
            );
            let module = if burn.is_positive() {
                status.pool().ok_or("missing pool")?
            } else {
                "-"
            };
            assert_eq!(module, *pool, "{row}");
        }
    }
    Ok(())
}

#[test]
fn charge_after_earlier_delegation_slashes_can_be_negative()
-> Result<(), Box<dyn std::error::Error>> {
    let remaining = Int::from_i64(-2);
    let tokens = Int::from_u64(4);
    assert!(validator_slash(SdkVersion::OsmosisV0_50_14V30, remaining.clone(), &tokens)?.is_none());
    let legacy = validator_slash(SdkVersion::Celestia(CelestiaSdk::V0_46), remaining, &tokens)?
        .ok_or("legacy zero burn skipped")?;
    assert_eq!(legacy.burn, Int::zero());
    assert_eq!(legacy.fraction, Some(LegacyDec::zero()));
    assert_eq!(BondStatus::Unspecified.pool(), None);
    Ok(())
}
