//! Compare effective module versions from the pinned Go application checkouts.
use cosmos_sdk_version::{
    CelestiaSdk, EvidenceVersion, IbcVersion, ModuleVersions, PacketForwardVersion, SdkVersion,
    TokenFactoryVersion, WasmdVersion,
};

fn pair(s: &str) -> Result<(&str, &str), &'static str> {
    s.split_once('@').ok_or("missing module tag")
}

#[test]
fn read_exact_replacements_from_the_release_checkouts() -> Result<(), &'static str> {
    let rows = concat!(include_str!("modules.tsv"), include_str!("upgrade.tsv"));
    assert_eq!(rows.lines().count(), 11);
    for row in rows.lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [label, sdk, ibc, evidence, wasm, pfm, factory] = fields.as_slice() else {
            return Err("bad release row");
        };
        let contract = if *wasm == "-" {
            None
        } else {
            Some(pair(wasm)?)
        };
        let token_factory = if *factory == "-" {
            None
        } else {
            Some(pair(factory)?)
        };
        let versions = ModuleVersions::from_modules(
            pair(sdk)?,
            pair(ibc)?,
            pair(evidence)?,
            contract,
            Some(pair(pfm)?),
            token_factory,
        )
        .ok_or("unrecognized module")?;
        assert_eq!((versions.sdk.module(), versions.sdk.tag()), pair(sdk)?);
        assert_eq!((versions.ibc.module(), versions.ibc.tag()), pair(ibc)?);
        assert_eq!(versions.wasmd.map(|v| (v.module(), v.tag())), contract);
        assert_eq!(
            versions.token_factory.map(|v| (v.module(), v.tag())),
            token_factory
        );
        let expected_factory = match *label {
            "gaia-v29" => Some(TokenFactoryVersion::CosmosV0_53_5),
            "osmosis-v33" => Some(TokenFactoryVersion::OsmosisV33_0_0),
            _ => None,
        };
        assert_eq!(versions.token_factory, expected_factory, "{label}");
        let (path, tag) = pair(pfm)?;
        let middleware = versions.packet_forward;
        assert_eq!(middleware.map(|v| (v.module(), v.tag())), Some((path, tag)));
        let expected = match *label {
            "celestia-v1" => {
                // The separate v6 execution driver owns this legacy middleware.
                assert_eq!(
                    path,
                    "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v6"
                );
                assert_eq!(tag, "v6.1.2");
                Some(PacketForwardVersion::UpstreamV6_1_2)
            }
            "celestia-v12" => Some(PacketForwardVersion::CelestiaV8_2_1),
            "gaia-v29" => Some(PacketForwardVersion::UpstreamV10_6_0),
            _ => Some(PacketForwardVersion::UpstreamV8_2_0),
        };
        assert_eq!(middleware, expected, "{label}");
        match *label {
            "celestia-v1" => {
                assert_eq!(versions.sdk, SdkVersion::Celestia(CelestiaSdk::V0_46));
                assert_eq!(versions.ibc, IbcVersion::CelestiaV6_3_0);
            }
            "celestia-v4" | "celestia-v5" => assert_eq!(versions.ibc, IbcVersion::UpstreamV8_7_0),
            "celestia-v6" | "celestia-v8" | "celestia-v9" | "celestia-v10" | "celestia-v11" => {
                assert_eq!(versions.ibc, IbcVersion::CelestiaV8_7_2);
            }
            "osmosis-v33" => {
                assert_eq!(versions.sdk, SdkVersion::OsmosisV0_50_14V30);
                assert_eq!(versions.ibc, IbcVersion::UpstreamV8_8_0);
                assert_eq!(versions.wasmd, Some(WasmdVersion::V0_54_12));
            }
            "celestia-v12" => {
                assert_eq!(versions.sdk, SdkVersion::Celestia(CelestiaSdk::V0_53_11));
                assert_eq!(versions.ibc, IbcVersion::CelestiaV8_8_0);
            }
            "gaia-v29" => {
                assert_eq!(versions.sdk, SdkVersion::UpstreamV0_53_9);
                assert_eq!(versions.ibc, IbcVersion::UpstreamV10_7_0);
                assert_eq!(versions.wasmd, Some(WasmdVersion::V0_60_11));
            }
            _ => return Err("unknown application"),
        }
        let selected = match *label {
            "celestia-v1" => EvidenceVersion::EmbeddedV0_46,
            "celestia-v10" | "celestia-v11" | "celestia-v12" => EvidenceVersion::CelestiaV0_1_2,
            "gaia-v29" => EvidenceVersion::UpstreamV0_2_0,
            _ => EvidenceVersion::UpstreamV0_1_1,
        };
        assert_eq!(versions.evidence, selected);
        assert_eq!(pair(evidence)?, (selected.module(), selected.tag()));
        if label.starts_with("celestia-") {
            assert!(versions.wasmd.is_none());
        }
    }
    Ok(())
}

#[test]
fn unknown_forks_and_local_replacements_do_not_select_a_default() {
    let sdk = ("github.com/cosmos/cosmos-sdk", "v0.53.9");
    let ibc = ("github.com/cosmos/ibc-go/v10", "v10.7.0");
    let evidence = ("cosmossdk.io/x/evidence", "v0.2.0");
    let unknown = ("../fork", "");
    let mismatched = ("github.com/cosmos/ibc-go/v8", "v8.7.2");
    assert_eq!(
        ModuleVersions::from_modules(unknown, ibc, evidence, None, None, None),
        None
    );
    assert_eq!(
        ModuleVersions::from_modules(sdk, mismatched, evidence, None, None, None),
        None
    );
    assert_eq!(
        ModuleVersions::from_modules(sdk, ibc, evidence, Some(unknown), None, None),
        None
    );
    assert_eq!(
        ModuleVersions::from_modules(sdk, ibc, unknown, None, None, None),
        None
    );
    assert_eq!(
        EvidenceVersion::from_module(evidence.0, "v0.1.2-celestia"),
        None
    );
    assert_eq!(
        EvidenceVersion::from_module("github.com/celestiaorg/cosmos-sdk/x/evidence", evidence.1),
        None
    );
    let embedded = EvidenceVersion::EmbeddedV0_46;
    let legacy = (embedded.module(), embedded.tag());
    assert_eq!(
        ModuleVersions::from_modules(sdk, ibc, legacy, None, None, None),
        None
    );
    assert_eq!(
        ModuleVersions::from_modules(legacy, ibc, evidence, None, None, None),
        None
    );
    let bare = ModuleVersions::from_modules(sdk, ibc, evidence, None, None, None);
    assert!(bare.is_some());
    assert_eq!(bare.and_then(|v| v.token_factory), None);
    for replacement in [
        unknown,
        ("github.com/cosmos/tokenfactory", "v33.0.0"),
        ("github.com/osmosis-labs/osmosis/v33", "v0.53.5"),
    ] {
        assert_eq!(
            ModuleVersions::from_modules(sdk, ibc, evidence, None, None, Some(replacement)),
            None
        );
    }
    assert_eq!(bare.and_then(|v| v.packet_forward), None);
    assert_eq!(
        ModuleVersions::from_modules(sdk, ibc, evidence, None, Some(unknown), None),
        None
    );
}
