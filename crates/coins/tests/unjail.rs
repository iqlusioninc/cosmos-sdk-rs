//! Keeper.Unjail on a validator with 100 tokens and three shares.
use cosmos_sdk_coins::staking::{
    ExchangeRate, UnjailError, check_unjail_signing, check_unjail_stake,
};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn decide(
    sdk: SdkVersion,
    held: &str,
    jailed: bool,
    signing: &str,
) -> Result<std::result::Result<(), UnjailError>> {
    if signing == "missing" {
        return Ok(Err(UnjailError::NoValidator(sdk)));
    }
    if held == "-" {
        return Ok(Err(UnjailError::NoSelfDelegation(sdk)));
    }
    let rate = ExchangeRate {
        tokens: &Int::from_u64(100),
        shares: &LegacyDec::new(3),
    };
    let stake = rate.tokens_from_shares(&held.parse()?)?;
    let deadline = match signing {
        "none" => None,
        "expired" | "tombstone" => Some(99),
        "equal" => Some(100),
        "future" => Some(101),
        _ => return Err(signing.to_owned().into()),
    };
    let result = check_unjail_stake(&stake, &Int::from_u64(40), jailed).and_then(|()| {
        let Some(deadline) = deadline else {
            return Ok(());
        };
        let now = 1_750_000_000_000_000_100;
        check_unjail_signing(signing == "tombstone", now, now - 100 + deadline)
    });
    Ok(result)
}

#[test]
fn keeper_checks_stake_before_deadline_and_preserves_error_codes() -> Result<()> {
    let common = include_str!("fixtures/unjail.tsv");
    let legacy = include_str!("fixtures/unjail-legacy.tsv");
    for sdk in [
        SdkVersion::Celestia(CelestiaSdk::V0_46),
        SdkVersion::Celestia(CelestiaSdk::V0_52_12),
        SdkVersion::OsmosisV0_50_14V30,
        SdkVersion::UpstreamV0_53_9,
    ] {
        let missing = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            legacy
        } else {
            include_str!("fixtures/unjail-missing.tsv")
        };
        let mut count = 0;
        for line in common.lines().chain(missing.lines()) {
            let row: Vec<_> = line.split('\t').collect();
            let [held, jailed, signing, codespace, code, message] = row.as_slice() else {
                return Err(line.into());
            };
            let (space, number, log) = match decide(sdk, held, jailed.parse()?, signing)? {
                Ok(()) => ("", 0, "ok".to_owned()),
                Err(e) => (e.codespace(), e.code(), e.to_string()),
            };
            assert_eq!(space, *codespace, "{line}");
            assert_eq!(number, code.parse::<u32>()?, "{line}");
            assert_eq!(log, *message, "{line}");
            count += 1;
        }
        assert_eq!(count, 52);
    }
    Ok(())
}
