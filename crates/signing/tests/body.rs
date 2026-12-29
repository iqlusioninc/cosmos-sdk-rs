//! Field decisions recorded from the ten Go SDK builds.
use cosmos_sdk_signing::body::UnknownFields;
use cosmos_sdk_version::SdkVersion;
use std::borrow::Cow;

#[test]
fn top_level_policy_matches_each_go_decoder() -> Result<(), Box<dyn std::error::Error>> {
    let rows = include_str!("fixtures/body.tsv");
    assert_eq!(rows.lines().count(), 52);
    for version in SdkVersion::SUPPORTED {
        for line in rows.lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let [wire, allow, seen, early, gaia] = fields.as_slice() else {
                return Err(line.into());
            };
            let wire = hex::decode(wire)?;
            let expected = if *version == SdkVersion::UpstreamV0_53_9 {
                gaia
            } else {
                early
            };
            let mut policy = UnknownFields::new(allow.parse()?);
            let known = policy.body_fields(*version, &wire);
            assert_eq!(
                known.is_ok(),
                expected.parse::<bool>()?,
                "{version:?} {line}"
            );
            assert_eq!(policy.seen(), seen.parse::<bool>()?, "{version:?} {line}");
            if let Ok(bytes) = known {
                assert_eq!(matches!(bytes, Cow::Owned(_)), policy.seen());
                if !policy.seen() {
                    assert_eq!(bytes, wire);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn only_unknown_noncritical_fields_are_removed_from_the_decode_view()
-> Result<(), Box<dyn std::error::Error>> {
    let mut policy = UnknownFields::new(true);
    let extra = b"\xe2\x44\x02\0\xff";
    let memo = b"\x12\0";
    let option = b"\xfa\x7f\x02\x0a\0";
    let wire = [&extra[..], memo, extra, option, extra].concat();
    let body = policy
        .body_fields(SdkVersion::OsmosisV0_50_14V30, &wire)
        .map_err(|e| e.to_string())?;
    assert!(policy.seen());
    assert_eq!(body, [&memo[..], option].concat());
    Ok(())
}

#[test]
fn malformed_tags_and_groups_stop_the_flat_reader() {
    for wire in [
        b"\x00\x01".as_slice(),
        b"\xe3\x44\xe4\x44",
        b"\xe4\x44",
        b"\x80",
        b"\x12\x03a",
    ] {
        assert!(
            UnknownFields::new(true)
                .body_fields(SdkVersion::OsmosisV0_50_14V30, wire)
                .is_err()
        );
    }
}
