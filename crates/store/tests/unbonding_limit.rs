//! Compare the entry limit and parameter read against `HasMaxUnbondingDelegationEntries`.

use cosmos_sdk_store::staking::has_max_unbonding_entries;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn match_keeper_unbonding_limit_and_parameter_reads() -> Result<(), String> {
    for &version in SdkVersion::SUPPORTED {
        let cases = if version == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/unbonding-limit-legacy.tsv")
        } else {
            include_str!("fixtures/unbonding-limit.tsv")
        };
        assert_eq!(cases.lines().count(), 10);
        for row in cases.lines() {
            let mut fields = row.split('\t');
            let count = match fields.next().ok_or("missing count")? {
                "-1" => None,
                n => Some(n.parse::<usize>().map_err(|_| "invalid count")?),
            };
            let limit = fields
                .next()
                .ok_or("missing limit")?
                .parse::<u32>()
                .map_err(|_| "invalid limit")?;
            let full = fields
                .next()
                .ok_or("missing decision")?
                .parse::<bool>()
                .map_err(|_| "invalid decision")?;
            let read = fields
                .next()
                .ok_or("missing read")?
                .parse::<bool>()
                .map_err(|_| "invalid read")?;
            assert!(fields.next().is_none());
            let mut queried = false;
            let result = has_max_unbonding_entries(version, count, || {
                queried = true;
                Ok::<_, String>(limit)
            })?;
            assert_eq!(result, full, "{version:?} {row}");
            assert_eq!(queried, read, "{version:?} {row}");
        }
    }
    Ok(())
}

#[test]
fn propagate_parameter_errors_only_when_the_keeper_reads_the_limit() {
    for &version in SdkVersion::SUPPORTED {
        let missing = has_max_unbonding_entries(version, None, || Err("limit"));
        let expected = if version == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            Ok(false)
        } else {
            Err("limit")
        };
        assert_eq!(missing, expected);
        assert_eq!(
            has_max_unbonding_entries(version, Some(0), || Err("limit")),
            Err("limit")
        );
    }
}
