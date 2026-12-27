//! Factory denomination checks from the Hub and Osmosis modules.

use cosmos_sdk_types::DenomRules;
use cosmos_sdk_types::tokenfactory::{Error, create, parts};
use cosmos_sdk_version::SdkVersion;

#[test]
fn validate_with_the_applications_denom_rules() {
    let hub = DenomRules::for_sdk(SdkVersion::UpstreamV0_53_9);
    let osmo = DenomRules::for_sdk(SdkVersion::OsmosisV0_50_14V30);
    assert!(matches!(
        create(hub, "creator", "měna"),
        Err(Error::InvalidDenom(_))
    ));
    assert_eq!(
        create(osmo, "creator", "měna").as_deref(),
        Ok("factory/creator/měna")
    );
    assert_eq!(
        create(hub, "creator", "alloyed/allETH").as_deref(),
        Ok("factory/creator/alloyed/allETH")
    );
    assert_eq!(
        create(osmo, "creator", "").as_deref(),
        Ok("factory/creator/")
    );
}

#[test]
fn limits_are_bytes_and_only_apply_at_creation() {
    let rules = DenomRules::Osmosis;
    let creator = "a".repeat(75);
    let long = "a".repeat(76);
    assert_eq!(
        create(rules, &creator, &"π".repeat(22)).map(|s| s.len()),
        Ok(128)
    );
    assert_eq!(
        create(rules, &long, &"π".repeat(23)),
        Err(Error::SubdenomTooLong)
    );
    assert_eq!(create(rules, &long, "a"), Err(Error::CreatorTooLong));
    assert_eq!(create(rules, "a/b", "a"), Err(Error::InvalidCreator));
    let existing = format!("factory/creator/{long}");
    assert_eq!(parts(&existing), Some(("creator", long.as_str())));
}

#[test]
fn deconstruction_splits_only_at_the_first_two_slashes() {
    assert_eq!(
        parts("factory/creator/alloyed/allETH"),
        Some(("creator", "alloyed/allETH"))
    );
    assert_eq!(parts("factory/creator/"), Some(("creator", "")));
    for invalid in ["ibc/creator/subdenom", "factory/creator", "factory//token"] {
        assert_eq!(parts(invalid), None);
    }
}
