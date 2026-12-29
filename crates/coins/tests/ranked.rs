//! The same malformed rank can stop, return an error or take the Go
//! panic path depending on the record and the executing SDK.
use cosmos_sdk_coins::staking::{BondStatus, PowerReduction, RankDecision, RankError};
use cosmos_sdk_math::Int;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn compare_apply_validator_set_updates_with_the_keeper() -> Result<(), Box<dyn std::error::Error>> {
    let reduction = PowerReduction::default();
    let legacy = include_str!("fixtures/ranked.tsv");
    for (sdk, cases) in [
        (SdkVersion::Celestia(CelestiaSdk::V0_46), legacy),
        (SdkVersion::Celestia(CelestiaSdk::V0_52_12), legacy),
        (SdkVersion::OsmosisV0_50_14V30, legacy),
        (
            SdkVersion::UpstreamV0_53_9,
            include_str!("fixtures/ranked-v053.tsv"),
        ),
    ] {
        let mut count = 0;
        for line in cases.lines() {
            let [state, jailed, tokens, expected] = line.split('\t').collect::<Vec<_>>()[..] else {
                return Err("bad rank fixture".into());
            };
            let status = BondStatus::from_i32(state.parse()?);
            let tokens = Int::parse(tokens)?;
            let actual = match reduction.ranked(sdk, &tokens, status, jailed.parse()?) {
                Ok(RankDecision::Stop) => String::from("stop"),
                Ok(RankDecision::Retain(power)) => format!("retain:{power}"),
                Ok(RankDecision::Bond(power)) => format!("bond:{power}"),
                Err(RankError::Keeper(detail)) => format!("error:{detail}"),
                Err(RankError::Panic(detail)) => format!("panic:{detail}"),
                Err(RankError::Power(e)) => return Err(e.into()),
            };
            assert_eq!(actual, expected, "{sdk:?} {line}");
            count += 1;
        }
        assert_eq!(count, 24);
    }
    Ok(())
}

#[test]
fn jail_precedes_conversion_and_zero_power_precedes_status() {
    let sdk = SdkVersion::OsmosisV0_50_14V30;
    let reduction = PowerReduction {
        units: Int::from_u64(1),
    };
    let overflow = Int::from_u64(u64::MAX);
    let unknown = BondStatus::Unspecified;
    assert!(matches!(
        reduction.ranked(sdk, &overflow, unknown, true),
        Err(RankError::Panic(_))
    ));
    assert!(matches!(
        reduction.ranked(sdk, &overflow, unknown, false),
        Err(RankError::Power(_))
    ));
    assert_eq!(
        reduction.ranked(sdk, &Int::zero(), unknown, false),
        Ok(RankDecision::Stop)
    );
    assert_eq!(
        reduction.ranked(sdk, &Int::from_u64(9), BondStatus::Unbonding, false),
        Ok(RankDecision::Bond(9))
    );
}
