//! Compare unsorted, duplicate, nil and nonpositive SDK coins in wire order.

use cosmos_sdk_types::coins::validate;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

fn outcome(sdk: SdkVersion, coins: &[(&str, &str)]) -> String {
    let result = validate(
        sdk,
        coins,
        |c| c.0,
        |c| {
            c.1.parse::<i64>().map(|n| n > 0).map_err(
                |_| "panic: runtime error: invalid memory address or nil pointer dereference",
            )
        },
    );
    match result {
        Ok(()) => "ok".into(),
        Err(error) => error
            .into_message(|| format!("{}{}", coins[0].1, coins[0].0))
            .unwrap_or_else(str::to_owned),
    }
}

#[test]
fn raw_coins_match_the_linked_go_sdks() -> Result<(), &'static str> {
    for &sdk in SdkVersion::SUPPORTED {
        let fixtures = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => include_str!("fixtures/coins-legacy.tsv"),
            SdkVersion::OsmosisV0_50_14V30 => include_str!("fixtures/coins-osmosis.tsv"),
            _ => include_str!("fixtures/coins.tsv"),
        };
        assert_eq!(fixtures.lines().count(), 31);
        for line in fixtures.lines() {
            let (raw, want) = line
                .split_once('\t')
                .ok_or("missing expected validation result")?;
            let coins = raw
                .split_ascii_whitespace()
                .map(|entry| entry.rsplit_once(':').ok_or("missing amount"))
                .collect::<Result<Vec<_>, _>>()?;
            assert_eq!(outcome(sdk, &coins), want, "{sdk:?} {raw:?}");
        }
    }
    Ok(())
}
