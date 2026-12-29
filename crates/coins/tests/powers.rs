//! Validator selection compared with the SDK staking end blocker.

use cosmos_sdk_coins::staking::{LastPower, PowerDelta, PowerUpdates};
use cosmos_sdk_math::Int;
use cosmos_sdk_store::{length_prefixed, staking::power_index};
use cosmos_sdk_version::SdkVersion;
use prost::Message;
use std::{collections::BTreeMap, fmt::Write};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn decode(raw: &str) -> Result<Vec<u8>> {
    assert!(raw.is_ascii());
    assert_eq!(raw.len() % 2, 0);
    Ok((0..raw.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&raw[i..i + 2], 16))
        .collect::<std::result::Result<_, _>>()?)
}

fn encode(bytes: &[u8]) -> Result<String> {
    let mut text = String::new();
    for b in bytes {
        write!(&mut text, "{b:02x}")?;
    }
    Ok(text)
}

fn compare(sdk: SdkVersion, line: &str) -> Result<()> {
    let fields: Vec<_> = line.split('\t').collect();
    let [old, current, writes, abci, total] = fields.as_slice() else {
        return Err("invalid power fixture".into());
    };
    let mut ranked = BTreeMap::new();
    let mut committed = Int::zero();
    for (index, (raw, power)) in old.split(',').zip(current.split(',')).enumerate() {
        let op = u8::try_from(index + 1)?;
        let previous = if raw == "-" {
            None
        } else {
            let last = LastPower::from_store(sdk, decode(raw)?).map_err(|e| e.to_string())?;
            Some(last)
        };
        let n = power.parse()?;
        let key = power_index(n, &length_prefixed(&[op; 20])?);
        ranked.insert(key, (op, previous, n));
    }
    assert_eq!(ranked.len(), 3);
    let mut full = PowerUpdates::default();
    let mut sparse = PowerDelta::default();
    let mut changed = Vec::new();
    let mut updates = Vec::new();
    for (op, previous, power) in ranked.into_values().rev() {
        let next = full.select(previous.as_ref(), power)?;
        if let Some(last) = previous {
            let indexed = last.indexed().map_err(|e| e.to_string())?;
            committed = committed.checked_add(&Int::from_i64(indexed.value()))?;
            assert_eq!(sparse.replace(&indexed, power)?, next);
        }
        if let Some(value) = next {
            changed.push(format!("{op}:{}", encode(&value)?));
            updates.push(power.to_string());
        }
    }
    assert_eq!(changed.join(","), *writes, "{sdk:?} {line}");
    assert_eq!(updates.join(","), *abci, "{sdk:?} {line}");
    let result = full.finish();
    if !old.contains('-') {
        let adjusted = sparse
            .finish()
            .map(|d| committed.checked_add(&d))
            .transpose()?;
        assert_eq!(adjusted, result, "{sdk:?} {line}");
    }
    // sdk.IntProto and google.protobuf.StringValue both use field 1.
    let encoded = match result {
        None => "-".to_owned(),
        Some(n) => encode(&n.to_string().encode_to_vec())?,
    };
    assert_eq!(encoded, *total, "{sdk:?} {line}");
    Ok(())
}

#[test]
fn keeper_writes_and_validator_updates_match_each_release() -> Result<()> {
    for &sdk in SdkVersion::SUPPORTED {
        let cases = if sdk == SdkVersion::UpstreamV0_53_9 {
            include_str!("fixtures/validator-powers-v053.tsv")
        } else {
            include_str!("fixtures/validator-powers.tsv")
        };
        assert_eq!(cases.lines().count(), 9);
        for line in cases.lines() {
            compare(sdk, line)?;
        }
    }
    Ok(())
}

#[test]
fn previous_power_decoding_follows_the_keeper() -> Result<()> {
    assert!(LastPower::from_store(SdkVersion::UpstreamV0_53_9, vec![8]).is_err());
    let last = LastPower::from_store(SdkVersion::OsmosisV0_50_14V30, vec![8])
        .map_err(|e| e.to_string())?;
    let mut full = PowerUpdates::default();
    assert_eq!(full.select(Some(&last), 9)?, Some(vec![8, 9]));
    assert!(last.indexed().is_err());
    Ok(())
}

#[test]
fn removal_alone_rewrites_the_total_and_totals_can_exceed_i64() -> Result<()> {
    let mut full = PowerUpdates::default();
    full.removed();
    assert_eq!(full.finish(), Some(Int::zero()));
    let mut full = PowerUpdates::default();
    for _ in 0..2 {
        assert!(full.select(None, i64::MAX)?.is_some());
    }
    assert_eq!(full.finish(), Some(Int::from_u64(u64::MAX - 1)));
    Ok(())
}
