//! Token factory custom messages recorded from each Go binding package.
use cosmos_sdk_json::structure::Fail;
use cosmos_sdk_version::TokenFactoryVersion;
use cosmos_sdk_wasmd::tokenfactory::{Message, decode};
use serde_json::Value;
use std::error::Error;

const COSMOS: &str = include_str!("fixtures/tokenfactory/cosmos.tsv");
const OSMOSIS: &str = include_str!("fixtures/tokenfactory/osmosis.tsv");

fn body(case: &str, selection: &str, json: &str) -> Result<Message, Box<dyn Error>> {
    let mut body: Value = serde_json::from_str(json)?;
    // The keeper sees an unset math.Int before its MarshalJSON turns it into "0".
    if matches!(
        case,
        "mint-missing-amount" | "burn-missing-fields" | "force-transfer-defaults"
    ) {
        assert_eq!(body["amount"], "0");
        body["amount"] = Value::Null;
    }
    // The binding consumes both nil and empty lists by iterating their entries.
    if let Some(units) = body
        .get_mut("metadata")
        .and_then(|meta| meta.get_mut("denom_units"))
    {
        if units.is_null() {
            *units = Value::Array(Vec::new());
        }
        for unit in units.as_array_mut().ok_or("invalid units")? {
            if unit["aliases"].is_null() {
                unit["aliases"] = Value::Array(Vec::new());
            }
        }
    }
    Ok(match selection {
        "create_denom" => Message::CreateDenom(serde_json::from_value(body)?),
        "mint_tokens" => Message::MintTokens(serde_json::from_value(body)?),
        "change_admin" => Message::ChangeAdmin(serde_json::from_value(body)?),
        "burn_tokens" => Message::BurnTokens(serde_json::from_value(body)?),
        "set_metadata" => Message::SetMetadata(serde_json::from_value(body)?),
        "force_transfer" => Message::ForceTransfer(serde_json::from_value(body)?),
        other => return Err(other.into()),
    })
}

#[test]
fn either_plugin_decodes_before_selecting_a_branch() -> Result<(), Box<dyn Error>> {
    let mut inputs = Vec::new();
    for (version, release, rows) in [
        (
            TokenFactoryVersion::CosmosV0_53_5,
            "gaia-tokenfactory-v0.53.5",
            COSMOS,
        ),
        (TokenFactoryVersion::OsmosisV33_0_0, "osmosis-v33", OSMOSIS),
    ] {
        let mut cases = Vec::new();
        for row in rows.lines().skip(1) {
            let fields: Vec<_> = row.split('\t').collect();
            let [case, tag, selection, payload, error, raw] = fields.as_slice() else {
                return Err(row.into());
            };
            assert_eq!(*tag, release);
            let json = serde_json::from_str::<String>(raw)?;
            let got = decode(version, json.as_bytes()).map_err(Fail::into_text);
            let expected = match *selection {
                "unrecognized" => Ok(None),
                "decode_error" => Err((*error).to_owned()),
                _ => Ok(Some(body(case, selection, payload)?)),
            };
            assert_eq!(got, expected, "{release} {case}");
            cases.push((*case, json));
        }
        assert_eq!(cases.len(), 46);
        inputs.push(cases);
    }
    assert_eq!(inputs[0], inputs[1]);
    Ok(())
}

#[test]
fn unset_and_explicit_zero_are_distinct_before_keeper_validation() -> Result<(), String> {
    for &version in TokenFactoryVersion::SUPPORTED {
        for (raw, expected) in [
            (r#"{"mint_tokens":{}}"#, None),
            (r#"{"mint_tokens":{"amount":"0"}}"#, Some("0")),
            (
                r#"{"mint_tokens":{"amount":"1"},"mint_tokens":null,"mint_tokens":{}}"#,
                None,
            ),
        ] {
            let decoded = decode(version, raw.as_bytes()).map_err(Fail::into_text)?;
            let Some(Message::MintTokens(mint)) = decoded else {
                return Err("missing mint".into());
            };
            assert_eq!(mint.amount.map(|n| n.to_string()).as_deref(), expected);
        }
    }
    Ok(())
}
