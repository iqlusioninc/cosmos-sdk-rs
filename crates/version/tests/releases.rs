//! Go module replacements selected by the three Rust applications.

use cosmos_sdk_version::{CelestiaSdk as C, SdkVersion, StoreLayout};

#[test]
fn exact_replacements_and_compatibility_are_different_questions() {
    let tags = [
        (C::V0_46, "v1.31.2-sdk-v0.46.16"),
        (C::V0_50Celestia1_29, "v1.29.4-sdk-v0.50.14"),
        (C::V0_50Celestia1_31, "v1.31.0-sdk-v0.50.14"),
        (C::V0_51_8, "v0.51.8"),
        (C::V0_52_1, "v0.52.1"),
        (C::V0_52_6, "v0.52.6"),
        (C::V0_52_8, "v0.52.8"),
        (C::V0_52_12, "v0.52.12"),
        (C::V0_53_11, "v0.53.11"),
    ];
    for (release, tag) in tags {
        let version = SdkVersion::from(release);
        assert_eq!(version.tag(), tag);
        assert_eq!(
            SdkVersion::from_module(version.module(), tag),
            Some(version)
        );
        assert_eq!(version.module(), "github.com/celestiaorg/cosmos-sdk");
        assert_eq!(
            version.snapshot_format(),
            if release == C::V0_46 { 2 } else { 3 }
        );
        assert_eq!(version.commits_memory_stores(), release == C::V0_46);
        assert_eq!(version.signs_aux_tip(), release == C::V0_46);
        assert_eq!(
            version.store_layout() == StoreLayout::Legacy,
            release == C::V0_46
        );
    }
    let gaia = SdkVersion::UpstreamV0_53_9;
    let osmosis = SdkVersion::OsmosisV0_50_14V30;
    assert_eq!(gaia.to_string(), "github.com/cosmos/cosmos-sdk@v0.53.9");
    assert_eq!(
        osmosis.to_string(),
        "github.com/osmosis-labs/cosmos-sdk@v0.50.14-v30-osmo"
    );
    for version in [gaia, osmosis] {
        assert_eq!(
            SdkVersion::from_module(version.module(), version.tag()),
            Some(version)
        );
        assert_eq!(version.store_layout(), StoreLayout::Collections);
        assert_eq!(version.snapshot_format(), 3);
        assert!(!version.signs_aux_tip());
        assert!(!version.commits_memory_stores());
    }
}

#[test]
fn a_tag_does_not_identify_a_fork() {
    for (module, tag) in [
        ("github.com/cosmos/cosmos-sdk", "v0.52.12"),
        ("github.com/osmosis-labs/cosmos-sdk", "v0.50.14"),
        ("github.com/osmosis-labs/cosmos-sdk", "v0.53.9"),
        ("github.com/celestiaorg/cosmos-sdk", "v0.50.14-v30-osmo"),
        ("github.com/celestiaorg/cosmos-sdk", "v0.52.13"),
        ("github.com/cosmos/cosmos-sdk", "v0.53.9-rc.1"),
        ("github.com/cosmos/cosmos-sdk", "v0.53.9 "),
        ("", ""),
    ] {
        assert_eq!(SdkVersion::from_module(module, tag), None);
    }
}
