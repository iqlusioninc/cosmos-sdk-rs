//! Compare bank metadata and the first Go validation error, including the
//! Osmosis fork's treatment of Unicode denominations.

use cosmos_sdk_types::DenomRules;
use cosmos_sdk_types::metadata::{GenesisMetadata, Metadata, Unit};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use sha2::{Digest, Sha256};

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

#[test]
fn bank_genesis_metadata_matches_go() {
    let cases = [
        "ordinary-valid",
        "ibc-valid",
        "ibc-wrong-hash",
        "ibc-wrong-description",
        "ibc-uri",
        "ibc-uri-hash",
        "ibc-alias",
        "ibc-exponent",
        "ibc-bad-path",
        "ibc-leading-channel",
        "ibc-extra-unit",
        "ibc-simple-uppercase",
        "ibc-channel-plus",
        "ibc-empty-base",
        "ibc-two-hops",
        "ibc-channel-max",
        "ibc-channel-overflow",
        "ibc-channel-leading-zero",
        "ibc-empty-port",
        "ibc-invalid-port",
        "ibc-unit-pair",
        "ibc-symbol",
        "ibc-name",
    ];
    for &version in SdkVersion::SUPPORTED {
        let fixture = if version == SdkVersion::Celestia(CelestiaSdk::V0_53_11) {
            include_str!("fixtures/bank-genesis-v12.tsv")
        } else {
            include_str!("fixtures/bank-genesis.tsv")
        };
        assert_eq!(fixture.lines().count(), cases.len());
        for (case, row) in cases.iter().zip(fixture.lines()) {
            let fields: Vec<_> = row.split('\t').collect();
            assert_eq!(
                fields,
                [
                    *case,
                    if validate_genesis_case(version, case) {
                        "ok"
                    } else {
                        "error"
                    }
                ]
            );
        }
    }
}

fn trace(case: &str) -> (&'static str, &'static str) {
    match case {
        "ibc-bad-path" => ("transfer/notchannel", "uatom"),
        "ibc-leading-channel" => ("transfer/channel-7", "transfer/channel-9/uatom"),
        "ibc-simple-uppercase" => ("transfer/channel-7", "ᾀfoo"),
        "ibc-channel-plus" => ("transfer/channel-+1", "uatom"),
        "ibc-empty-base" => ("transfer/channel-7", ""),
        "ibc-two-hops" => (
            "transfer/channel-7/port._+-#[]<>/channel-4",
            "factory/alice/token",
        ),
        "ibc-channel-max" => ("transfer/channel-18446744073709551615", "uatom"),
        "ibc-channel-overflow" => ("transfer/channel-18446744073709551616", "uatom"),
        "ibc-channel-leading-zero" => ("transfer/channel-00000000000000000007", "uatom"),
        "ibc-empty-port" => ("/channel-1", "uatom"),
        "ibc-invalid-port" => ("p@rt/channel-2", "uatom"),
        "ibc-unit-pair" => ("transfer/channel-7", "burn/channel-7"),
        _ => ("transfer/channel-7", "uatom"),
    }
}

fn validate_genesis_case(version: SdkVersion, case: &str) -> bool {
    let (path, denom) = trace(case);
    let display = if case == "ordinary-valid" {
        "uatom".to_owned()
    } else {
        format!("{path}/{denom}")
    };
    let digest = Sha256::digest(display.as_bytes());
    let base = match case {
        "ordinary-valid" => "uatom".to_owned(),
        "ibc-wrong-hash" => format!("ibc/{}", "A".repeat(64)),
        _ => format!("ibc/{digest:X}"),
    };
    let description = match case {
        "ordinary-valid" => String::new(),
        "ibc-wrong-description" => "IBC token".to_owned(),
        _ => format!("IBC token from {display}"),
    };
    let uri = if case == "ibc-uri" {
        "https://example.invalid/token"
    } else {
        ""
    };
    let uri_hash = if case == "ibc-uri-hash" {
        "deadbeef"
    } else {
        ""
    };
    let symbol = if case == "ibc-symbol" {
        "wrong".to_owned()
    } else if case == "ibc-simple-uppercase" {
        "ᾈFOO".to_owned()
    } else if case == "ordinary-valid" {
        "ATOM".to_owned()
    } else {
        cosmos_sdk_types::unicode::go_uppercase(denom.as_bytes())
    };
    let name = if case == "ibc-name" {
        "wrong".to_owned()
    } else if case == "ordinary-valid" {
        "Atom".to_owned()
    } else {
        format!("{display} IBC token")
    };
    let metadata = GenesisMetadata {
        metadata: Metadata {
            name: &name,
            symbol: &symbol,
            base: &base,
            display: &display,
        },
        description: &description,
        uri,
        uri_hash,
    };
    let mut aliases = Vec::new();
    if case == "ibc-alias" {
        aliases.push("atom".to_owned());
    }
    let exponent = u32::from(case == "ibc-exponent");
    let mut units = vec![Unit {
        denom,
        exponent,
        aliases: &aliases,
    }];
    if case == "ibc-extra-unit" {
        units.push(Unit {
            denom: "atom",
            exponent: 6,
            aliases: &[],
        });
    }
    metadata
        .validate_genesis(version, DenomRules::for_sdk(version), units)
        .is_ok()
}
