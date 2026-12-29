//! Validator selection compared with the SDK staking end blocker.

use cosmos_sdk_coins::staking::{
    BONDED_POOL, BondStatus, LastPower, NOT_BONDED_POOL, PoolTransfer, PowerDelta, PowerReduction,
    PowerUpdates, RankDecision, ValidatorSelection,
};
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

fn joined(values: &[String]) -> String {
    if values.is_empty() {
        "-".to_owned()
    } else {
        values.join(",")
    }
}

// Put the final token balances through the real power index order. The
// fixture records the order of database writes, removals and ABCI updates
// plus the single net pool movement (including fractions of a voting unit).
fn selection(sdk: SdkVersion, line: &str) -> Result<()> {
    let fields: Vec<_> = line.split('\t').collect();
    let [
        max,
        prior,
        balances,
        writes,
        removed,
        updates,
        movement,
        total,
    ] = fields.as_slice()
    else {
        return Err("bad selection row".into());
    };
    let mut last = BTreeMap::new();
    let mut ranks = BTreeMap::new();
    let mut balances_by_operator = BTreeMap::new();
    for (index, (previous, current)) in prior.split(',').zip(balances.split(',')).enumerate() {
        let op = vec![u8::try_from(index + 1)?; 20];
        let n: i64 = previous.parse()?;
        if n > 0 {
            last.insert(
                op.clone(),
                LastPower::from_store(sdk, n.encode_to_vec()).map_err(|e| e.to_string())?,
            );
        }
        let tokens = Int::parse(current)?;
        let power = PowerReduction::default().potential(&tokens)?;
        balances_by_operator.insert(op.clone(), tokens);
        ranks.insert(power_index(power, &length_prefixed(&op)?), (op, n == 0));
    }
    let mut set = ValidatorSelection::new(last);
    let mut changes = Vec::new();
    let mut evicted = Vec::new();
    let mut emitted = Vec::new();
    for (op, joining) in ranks.into_values().rev().take(max.parse()?) {
        let status = if joining {
            BondStatus::Unbonded
        } else {
            BondStatus::Bonded
        };
        let tokens = &balances_by_operator[&op];
        let (power, bond) = match PowerReduction::default().ranked(sdk, tokens, status, false)? {
            RankDecision::Stop => break,
            RankDecision::Bond(power) => (power, Some(tokens)),
            RankDecision::Retain(power) => (power, None),
        };
        if let Some(encoded) = set.select(&op, power, bond)? {
            changes.push(format!("{}:{}", op[0], encode(&encoded)?));
            emitted.push(power.to_string());
        }
    }
    let (departing, mut result) = set.removals();
    for op in departing {
        result.unbond(&balances_by_operator[&op])?;
        evicted.push(op[0].to_string());
        emitted.push("0".to_owned());
    }
    assert_eq!(joined(&changes), *writes, "{sdk:?} {line}");
    assert_eq!(joined(&evicted), *removed, "{sdk:?} {line}");
    assert_eq!(joined(&emitted), *updates, "{sdk:?} {line}");
    let pools = match result.transfer()? {
        Some(PoolTransfer::Bond(n)) => format!("{NOT_BONDED_POOL}>{BONDED_POOL}:{n}"),
        Some(PoolTransfer::Unbond(n)) => format!("{BONDED_POOL}>{NOT_BONDED_POOL}:{n}"),
        None => "-".to_owned(),
    };
    assert_eq!(pools, *movement, "{sdk:?} {line}");
    let encoded = match result.total_power {
        Some(n) => encode(&n.to_string().encode_to_vec())?,
        None => "-".to_owned(),
    };
    assert_eq!(encoded, *total, "{sdk:?} {line}");
    Ok(())
}

#[test]
fn bounded_validator_selection_matches_pinned_keepers() -> Result<()> {
    let rows = include_str!("fixtures/validator-selection.tsv");
    assert_eq!(rows.lines().count(), 14);
    for &sdk in SdkVersion::SUPPORTED {
        for line in rows.lines() {
            selection(sdk, line)?;
        }
    }
    Ok(())
}
