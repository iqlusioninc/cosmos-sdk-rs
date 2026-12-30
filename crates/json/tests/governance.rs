//! Proposal metadata as decoded by the pinned Go types and submitted through x/gov.
use cosmos_sdk_json::governance::{MetadataError, check_metadata, metadata_title_summary};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn go_proposal_metadata() -> Result<(), Box<dyn std::error::Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let cases = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/metadata-legacy.tsv")
        } else {
            include_str!("fixtures/metadata.tsv")
        };
        assert_eq!(cases.lines().count(), 29);
        for row in cases.lines() {
            let (raw, rest) = row.split_once('\t').ok_or(row)?;
            let (decoded, expected) = rest.split_once('\t').ok_or(row)?;
            let raw = hex::decode(raw)?;
            let fields = metadata_title_summary(sdk, &raw);
            let actual = fields.map_or_else(
                || "-".to_owned(),
                |(title, summary)| format!("{}:{}", hex::encode(title), hex::encode(summary)),
            );
            assert_eq!(actual, decoded, "{sdk} {row}");
            let result = check_metadata(sdk, false, &raw, b"title", b"summary");
            let outcome = match result {
                Ok(()) => "1:1uosmo",
                Err(MetadataError::NoMessages) => "first:gov/11",
                Err(MetadataError::Title(_) | MetadataError::Summary(_)) => "first:gov/5",
            };
            assert_eq!(outcome, expected, "{sdk} {row}");
        }
    }
    Ok(())
}

#[test]
fn messages_allow_empty_metadata_and_the_first_mismatch_wins() {
    for &sdk in SdkVersion::SUPPORTED {
        assert_eq!(check_metadata(sdk, true, b"", b"t", b"s"), Ok(()));
    }
    let sdk = SdkVersion::OsmosisV0_50_14V30;
    let raw = br#"{"title":"T","summary":"S"}"#;
    assert_eq!(
        check_metadata(sdk, true, raw, b"t", b"s"),
        Err(MetadataError::Title("T".to_owned()))
    );
    assert_eq!(
        check_metadata(sdk, true, raw, b"T", b"s"),
        Err(MetadataError::Summary("S".to_owned()))
    );
}
