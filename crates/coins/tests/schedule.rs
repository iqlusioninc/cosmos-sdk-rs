//! Fee movement from the distribution `BeginBlocker` in all supported SDKs.

use cosmos_sdk_coins::distribution::BlockAllocation;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::collections::HashSet;

#[test]
fn empty_commits_follow_the_executing_sdk() -> Result<(), Box<dyn std::error::Error>> {
    let mut seen = HashSet::new();
    for row in include_str!("fixtures/schedule.tsv").lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [version, height, sent, credited] = fields.as_slice() else {
            return Err("invalid fee movement row".into());
        };
        let (module, tag) = version.split_once('@').ok_or("unversioned module")?;
        let sdk = SdkVersion::from_module(module, tag).ok_or("unknown SDK")?;
        let height = height.parse::<i64>()?;
        assert!(seen.insert((sdk, height)));
        let (amount, pool) = match BlockAllocation::for_height(sdk, height) {
            BlockAllocation::Deferred => ("0", "0.000000000000000000"),
            BlockAllocation::PreviousProposer | BlockAllocation::Voters => {
                ("7", "7.000000000000000000")
            }
        };
        assert_eq!(amount, *sent, "{version} at {height}");
        assert_eq!(pool, *credited, "{version} at {height}");
    }
    for &sdk in SdkVersion::SUPPORTED {
        for height in [1, 2, 49, 50, 51, 100] {
            assert!(seen.contains(&(sdk, height)));
        }
    }
    Ok(())
}

#[test]
fn only_the_legacy_release_looks_up_the_previous_proposer() {
    for &sdk in SdkVersion::SUPPORTED {
        let expected = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            BlockAllocation::PreviousProposer
        } else {
            BlockAllocation::Voters
        };
        assert_eq!(BlockAllocation::for_height(sdk, 50), expected);
        assert_eq!(
            BlockAllocation::for_height(sdk, 0),
            BlockAllocation::Deferred
        );
    }
}
