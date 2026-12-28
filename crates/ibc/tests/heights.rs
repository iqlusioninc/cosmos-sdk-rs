//! Compare ICS-02 parsing and canonical output with all three ibc-go builds.
use cosmos_sdk_ibc::{Height, HeightError, host};

#[test]
fn parse_and_display_match_ibc_go() -> Result<(), Box<dyn std::error::Error>> {
    let rows = include_str!("heights.tsv");
    assert_eq!(rows.lines().count(), 25);
    for row in rows.lines() {
        let (raw, expected) = row.split_once('\t').ok_or("missing result")?;
        let text = String::from_utf8(hex::decode(raw).map_err(|_| "invalid hex input")?)?;
        let actual = match text.parse::<Height>() {
            Ok(h) => {
                let canonical = h.to_string();
                assert_eq!(canonical, host::height_string(h));
                assert_eq!(canonical.parse::<Height>(), Ok(h));
                canonical
            }
            Err(HeightError::Format) => "format".to_owned(),
            Err(HeightError::RevisionNumber) => "revision".to_owned(),
            Err(HeightError::RevisionHeight) => "height".to_owned(),
        };
        assert_eq!(actual, expected, "{text:?}");
    }
    Ok(())
}
