//! Results from the v0.54.12 and v0.60.11 wasmd staking queriers.
use cosmos_sdk_coins::staking::ExchangeRate;
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_wasmd::staking::{Delegation, Error, all_delegations};
use cosmos_sdk_wasmd::{AddressApi, Verifier, Version};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn host(prefix: &str, version: Version) -> AddressApi<'_> {
    AddressApi {
        prefix,
        version,
        verifier: if prefix == "osmo" {
            Verifier::Osmosis
        } else {
            Verifier::Sdk
        },
    }
}

fn case(api: AddressApi<'_>, row: &[&str]) -> Result<()> {
    let prefix = format!("{}valoper", api.prefix);
    let validator = AddressApi {
        prefix: &prefix,
        ..api
    };
    let owner = api.humanize(&hex::decode(row[1])?).0?;
    let mut rows = Vec::new();
    let mut rates = std::collections::BTreeMap::new();
    for spec in row[3].split(';').filter(|s| *s != "-") {
        let v: Vec<_> = spec.split(',').collect();
        assert_eq!(v.len(), 4);
        let op = hex::decode(v[0])?;
        rows.push(Delegation {
            delegator: owner.clone(),
            validator: validator.humanize(&op).0?,
            shares: LegacyDec::unmarshal(v[3].as_bytes())?,
        });
        rates.insert(
            op,
            (
                Int::unmarshal(v[1].as_bytes())?,
                LegacyDec::unmarshal(v[2].as_bytes())?,
            ),
        );
    }
    // The scan and denom are inputs. Compare only the lookups made by the helper.
    let mut order = Vec::new();
    let output = all_delegations(api, row[2], rows, |op, shares| {
        order.push(hex::encode(op));
        let (tokens, supply) = &rates[op];
        ExchangeRate {
            tokens,
            shares: supply,
        }
        .tokens_from_shares(&shares)
        .map(|v| v.truncate_int())
    })
    .map_err(|err| format!("failed to query staking: {err:?}"))?;
    let expected = row[4].split(',').skip(2).collect::<Vec<_>>();
    assert_eq!(order, expected);
    assert_eq!(serde_json::to_string(&output)?, row[5]);
    Ok(())
}

#[test]
fn staking_responses_and_lookups_match_both_wasmd_keepers() -> Result<()> {
    let mut count = 0;
    for line in include_str!("fixtures/delegations.tsv").lines() {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 6);
        for version in [Version::V0_54_12, Version::V0_60_11] {
            case(host(row[0], version), &row)?;
            count += 1;
        }
    }
    assert_eq!(count, 20);
    Ok(())
}

#[test]
fn stored_addresses_are_validated_before_each_lookup_and_normalized() -> Result<()> {
    let api = host("osmo", Version::V0_54_12);
    let val = AddressApi {
        prefix: "osmovaloper",
        ..api
    };
    let owner = api.humanize(&[7; 32]).0?;
    let operator = val.humanize(&[8; 20]).0?;
    let mut entry = Delegation {
        delegator: owner.to_uppercase(),
        validator: operator.to_uppercase(),
        shares: 7u64,
    };
    let output = all_delegations(api, "uosmo", [entry.clone()], |_, shares| {
        Ok::<_, ()>(shares)
    })
    .map_err(|err| format!("address normalization failed: {err:?}"))?;
    let data = serde_json::to_value(&output)?;
    assert_eq!(data["delegations"][0]["delegator"], owner);
    assert_eq!(data["delegations"][0]["validator"], operator);
    let mut calls = 0;
    let mut lookup = |_: &[u8], _: u64| {
        calls += 1;
        Err::<u64, _>("staking read")
    };
    let error = all_delegations(api, "uosmo", [entry.clone(), entry.clone()], &mut lookup);
    assert!(matches!(error, Err(Error::Lookup("staking read"))));
    entry.validator = owner;
    let error = all_delegations(api, "uosmo", [entry.clone()], &mut lookup);
    assert!(matches!(error, Err(Error::Validator(_))));
    entry.delegator = operator;
    let error = all_delegations(api, "uosmo", [entry], &mut lookup);
    assert!(matches!(error, Err(Error::Delegator(_))));
    assert_eq!(calls, 1);
    Ok(())
}
