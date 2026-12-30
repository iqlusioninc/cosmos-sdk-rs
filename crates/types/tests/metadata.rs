//! Compare bank metadata and the first Go validation error, including the
//! Osmosis fork's treatment of Unicode denominations.

use cosmos_sdk_types::DenomRules;
use cosmos_sdk_types::metadata::{Metadata, Unit};
use cosmos_sdk_version::SdkVersion;

#[test]
fn bank_metadata_matches_every_sdk() -> Result<(), &'static str> {
    for &version in SdkVersion::SUPPORTED {
        let rows = match version {
            SdkVersion::OsmosisV0_50_14V30 => include_str!("fixtures/metadata-osmosis.tsv"),
            _ => include_str!("fixtures/metadata.tsv"),
        };
        assert_eq!(rows.lines().count(), 32);
        for row in rows.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [name, symbol, base, display, units, expected] = fields.as_slice() else {
                return Err("bad metadata fixture");
            };
            let metadata = Metadata {
                name,
                symbol,
                base,
                display,
            };
            let mut parsed = Vec::new();
            for token in units.split(' ').filter(|unit| !unit.is_empty()) {
                let mut parts = token.split(',');
                let denom = parts.next().ok_or("missing denomination")?;
                let exponent = parts
                    .next()
                    .ok_or("missing exponent")?
                    .parse::<u32>()
                    .map_err(|_| "invalid exponent")?;
                let aliases: Vec<String> = parts.map(str::to_owned).collect();
                parsed.push((denom, exponent, aliases));
            }
            let units = parsed.iter().map(|(denom, exponent, aliases)| Unit {
                denom,
                exponent: *exponent,
                aliases,
            });
            let actual = metadata
                .validate(DenomRules::for_sdk(version), units)
                .map_or_else(|error| error.to_string(), |()| "ok".to_owned());
            assert_eq!(actual, *expected, "{version:?} {row}");
        }
    }
    Ok(())
}
