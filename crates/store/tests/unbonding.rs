//! Compare successive calls to `SetUnbondingDelegationEntry` and `InsertUBDQueue`.

use cosmos_sdk_store::length_prefixed;
use cosmos_sdk_store::staking::{self, UnbondingId, UnbondingKind};
use cosmos_sdk_version::StoreLayout;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Entry {
    height: i64,
    nanos: i128,
    amount: u64,
    id: u64,
}

#[test]
fn keeper_merges_and_writes_match_each_layout() -> Result<(), Box<dyn std::error::Error>> {
    let owner = length_prefixed(&[0; 20])?;
    let mut address = [0; 20];
    address[0] = 1;
    let validator = length_prefixed(&address)?;
    let primary = staking::unbonding(&owner, &validator);
    let reverse = staking::unbonding_by_validator(&owner, &validator);
    for (layout, fixtures) in [
        (
            StoreLayout::Collections,
            include_str!("fixtures/unbonding.tsv"),
        ),
        (
            StoreLayout::Legacy,
            include_str!("fixtures/unbonding-legacy.tsv"),
        ),
    ] {
        assert_eq!(fixtures.lines().count(), 8);
        let mut counter = None;
        let mut entries = Vec::<Entry>::new();
        let mut queue = BTreeMap::<i128, usize>::new();
        for row in fixtures.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            assert_eq!(fields.len(), 6);
            let height = fields[0].parse::<i64>()?;
            let nanos = fields[1].parse::<i128>()?;
            let amount = fields[2].parse::<u64>()?;
            let mut writes = Vec::new();
            let id = UnbondingId::next(layout, |key| {
                assert_eq!(layout, StoreLayout::Collections);
                assert_eq!(key, &[0x37]);
                Ok::<_, std::convert::Infallible>(counter)
            })?;
            if let UnbondingId::Indexed(n) = id {
                counter = Some(n);
                writes.push(format!("{}={n:016x}", hex::encode(staking::UNBONDING_ID)));
            }
            let merged = id.merge_index(height, nanos, entries.iter().map(|e| (e.height, e.nanos)));
            if let Some(i) = merged {
                entries[i].amount += amount;
            } else {
                entries.push(Entry {
                    height,
                    nanos,
                    amount,
                    id: id.value(),
                });
            }
            writes.push(hex::encode(&primary));
            writes.push(format!("{}=", hex::encode(&reverse)));
            if merged.is_none() {
                id.write_indexes(UnbondingKind::Delegation, primary.clone(), |key, value| {
                    writes.push(format!("{}={}", hex::encode(key), hex::encode(value)));
                    Ok::<_, std::convert::Infallible>(())
                })?;
            }
            let time = format!("2024-07-03T09:46:40.{nanos:09}");
            writes.push(hex::encode(staking::unbonding_queue(time.as_bytes())));
            *queue.entry(nanos).or_default() += 1;
            assert_eq!(writes.join(","), fields[3]);
            let records: Vec<_> = entries
                .iter()
                .map(|e| {
                    format!(
                        "{}:{}:{}:{}:{}",
                        e.height, e.nanos, e.amount, e.amount, e.id
                    )
                })
                .collect();
            assert_eq!(records.join(","), fields[4]);
            assert_eq!(queue[&nanos].to_string(), fields[5]);
        }
    }
    Ok(())
}

#[test]
fn counter_wrap_and_failed_index_writes_keep_go_order() -> Result<(), &'static str> {
    let id = UnbondingId::next(StoreLayout::Collections, |_| Ok(Some(u64::MAX)))?;
    assert_eq!(id, UnbondingId::Indexed(0));
    assert_eq!(id.merge_index(12, 5, [(12, 5), (12, 5)]), Some(0));
    let failed = UnbondingId::next(StoreLayout::Collections, |_| Err("read"));
    assert_eq!(failed, Err("read"));
    let mut writes = Vec::new();
    let result = id.write_indexes(UnbondingKind::Validator, vec![7], |key, value| {
        writes.push((key, value));
        Err("index")
    });
    assert_eq!(result, Err("index"));
    assert_eq!(writes, [(staking::unbonding_index(0), vec![7])]);
    for (kind, tag) in [
        (UnbondingKind::Redelegation, 2_u64),
        (UnbondingKind::Validator, 3),
    ] {
        writes.clear();
        id.write_indexes(kind, vec![9], |key, value| {
            writes.push((key, value));
            Ok(())
        })?;
        assert_eq!(
            writes[1],
            (staking::unbonding_type(0), tag.to_be_bytes().to_vec())
        );
    }
    Ok(())
}
