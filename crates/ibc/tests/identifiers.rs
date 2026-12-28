//! The same host calls against Celestia, Osmosis and Gaia's module graphs.

use cosmos_sdk_ibc::{
    IbcGo,
    host::{self, Identifier},
};

#[test]
fn host_identifiers_match_go_including_validation_order() -> Result<(), hex::FromHexError> {
    for (release, vectors) in [
        (IbcGo::V8, include_str!("identifiers-v8.tsv")),
        (IbcGo::V10, include_str!("identifiers-v10.tsv")),
    ] {
        assert_eq!(vectors.lines().count(), 28);
        for row in vectors.lines() {
            let cells: Vec<_> = row.split('\t').collect();
            assert_eq!(cells.len(), 6);
            let raw = hex::decode(cells[0])?;
            assert_eq!(host::is_valid_id(&raw).to_string(), cells[1]);
            for (kind, expected) in [
                Identifier::Client,
                Identifier::Connection,
                Identifier::Channel,
                Identifier::Port,
            ]
            .into_iter()
            .zip(&cells[2..])
            {
                let result = release.validate_identifier(kind, &raw);
                let want = if *expected == "-" {
                    Vec::new()
                } else {
                    hex::decode(expected)?
                };
                assert_eq!(result.is_ok(), want.is_empty());
                if let Err(err) = result {
                    let text = String::from_utf8_lossy(&raw);
                    let got = format!("{}: invalid identifier", err.log(&text));
                    assert_eq!(got, String::from_utf8_lossy(&want), "{kind:?} {release:?}");
                }
            }
        }
    }
    Ok(())
}
