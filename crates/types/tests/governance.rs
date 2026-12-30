//! Proposal limits compared with `MsgSubmitProposal` on each pinned Go SDK.
use cosmos_sdk_types::governance::{LengthError, Limits};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn go_submission_byte_limits() -> Result<(), Box<dyn std::error::Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let cases = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/governance-legacy.tsv")
        } else {
            include_str!("fixtures/governance.tsv")
        };
        assert_eq!(cases.lines().count(), 30);
        for row in cases.lines() {
            let columns: Vec<_> = row.split('\t').collect();
            let [limit, metadata, title, summary, expected] = columns.as_slice() else {
                return Err(row.into());
            };
            let limits = Limits::new(sdk, limit.parse()?);
            let result = limits.check_proposal(metadata.parse()?, title.parse()?, summary.parse()?);
            let outcome = match result {
                Ok(()) => "1:1uosmo",
                Err(LengthError::Metadata(_)) => "first:gov/15",
                Err(LengthError::Summary(_)) => "first:gov/22",
            };
            assert_eq!(outcome, *expected, "{sdk} {row}");
        }
    }
    Ok(())
}

#[test]
fn diagnostics_retain_the_first_rejected_length() {
    let limits = Limits::new(SdkVersion::UpstreamV0_53_9, 5);
    assert_eq!(limits.check_metadata(5), Ok(()));
    assert_eq!(limits.check_metadata(6), Err(LengthError::Metadata(6)));
    assert_eq!(
        limits.check_proposal(8, 7, 201),
        Err(LengthError::Metadata(8))
    );
    assert_eq!(
        limits.check_proposal(1, 7, 201),
        Err(LengthError::Summary(201))
    );
    assert_eq!(
        limits.check_proposal(1, 7, 200),
        Err(LengthError::Metadata(7))
    );
}
