//! Compare the three client keepers on revision parsing and replacement.

use cosmos_sdk_ibc::{
    IbcGo,
    revision::{is_revision_format, parse_chain_id},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn text(value: &str) -> Result<String> {
    let raw = value.strip_prefix('x').ok_or("missing byte marker")?;
    Ok(String::from_utf8(
        hex::decode(raw).map_err(|_| "invalid hex")?,
    )?)
}

#[test]
fn parses_and_rewrites_chain_revisions_in_the_selected_go_release() -> Result<()> {
    let targets = [0, 9, i64::MAX.unsigned_abs(), 1 << 63, u64::MAX];
    for (go, cases) in [
        (IbcGo::V8, include_str!("revisions-v8.tsv")),
        (IbcGo::V10, include_str!("revisions-v10.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 24);
        for row in cases.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [id, format, parsed, replacements @ ..] = fields.as_slice() else {
                return Err(row.into());
            };
            let raw = text(id)?;
            assert_eq!(is_revision_format(&raw), format.parse::<bool>()?, "{raw:?}");
            let actual = match parse_chain_id(&raw) {
                Ok(value) => value.to_string(),
                Err(error) => error.to_string(),
            };
            assert_eq!(actual, text(parsed)?, "{raw:?}");
            assert_eq!(replacements.len(), targets.len());
            for (n, expected) in targets.into_iter().zip(replacements) {
                let value = (*expected != "-").then(|| text(expected)).transpose()?;
                assert_eq!(go.set_revision_number(&raw, n), value, "{go:?} {raw:?} {n}");
            }
        }
    }
    Ok(())
}
