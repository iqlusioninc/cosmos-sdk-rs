//! Compact bank metadata as observed by the token factory's event consumers.

use cosmos_sdk_types::metadata::{Metadata, Record, Unit};

fn empty() -> Record<'static> {
    Record {
        metadata: Metadata {
            base: "",
            display: "",
            name: "",
            symbol: "",
        },
        description: "",
        uri: "",
        uri_hash: "",
    }
}

fn render(case: &str) -> Result<String, String> {
    let mut record = empty();
    let mut units = Vec::new();
    let first = ["unit".into(), "unit-alt".into(), "micro-unit".into()];
    let second = ["micro".into(), "small-unit".into(), "nano-unit".into()];
    let aliases = [String::new(), "a".into(), String::new(), "a".into()];
    let escaped = ["'".into(), "\"".into(), "Ω".into(), "\n".into()];
    match case {
        "empty" => {}
        "name" => record.metadata.name = "Atom",
        "ascii" => {
            record.description = "ordinary token";
            record.metadata = Metadata {
                base: "uatom",
                display: "atom",
                name: "Atom",
                symbol: "ATOM",
            };
            units.push(Unit {
                denom: "uatom",
                exponent: 0,
                aliases: &[],
            });
            units.push(Unit {
                denom: "atom",
                exponent: 6,
                aliases: &[],
            });
        }
        "rich" => {
            let denom = "factory/alice/unit";
            record.metadata = Metadata {
                base: denom,
                display: denom,
                name: "Café \"unit\"",
                symbol: "µ<Ω>",
            };
            record.description = "line one\nline two; quote=\"x\"; slash=\\; tab=\t; café";
            record.uri = "https://example.invalid/μ?x=1&y=2";
            record.uri_hash = "hash\tvalue";
            units.push(Unit {
                denom,
                exponent: 0,
                aliases: &first,
            });
            units.push(Unit {
                denom: "microunit",
                exponent: 6,
                aliases: &second,
            });
        }
        "units" => {
            units.push(Unit {
                denom: "",
                exponent: 0,
                aliases: &[],
            });
            units.push(Unit {
                denom: "",
                exponent: u32::MAX,
                aliases: &aliases,
            });
            units.push(Unit {
                denom: "über",
                exponent: 0,
                aliases: &escaped,
            });
        }
        "controls" => {
            record.description = "\x00\x01\x07\x08\t\n\x0b\x0c\r\x1b\x1f \x7e\x7f";
            record.uri_hash = "\u{2028}💡";
        }
        "uri" => record.uri = "ipfs://root/a?x=1&y=2",
        _ => return Err(case.into()),
    }
    Ok(record.compact_text(units))
}

#[test]
fn compact_text_matches_bank_metadata_string() -> Result<(), String> {
    let table = include_str!("fixtures/metadata-text.tsv");
    assert_eq!(table.lines().count(), 7);
    for line in table.lines() {
        let (case, text) = line.split_once('\t').ok_or(line)?;
        assert_eq!(format!("[{}]", render(case)?), text, "{case}");
    }
    Ok(())
}
