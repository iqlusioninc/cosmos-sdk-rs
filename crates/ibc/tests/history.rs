//! Compare ICS-07 update decisions and store writes with ibc-go v8 and v10.

use cosmos_sdk_ibc::tendermint::{
    ConsensusUpdate, consensus_metadata, header_time_in_order, height_from_iteration_key,
    iteration_key,
};
use cosmos_sdk_ibc::{Height, host};
use std::fmt::Write;

#[test]
fn history_matches_go() -> Result<(), Box<dyn std::error::Error>> {
    let history = [(10, 100), (30, 300)];
    let cases = include_str!("history.tsv");
    assert_eq!(cases.lines().count(), 16);
    for row in cases.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        assert_eq!(fields.len(), 6);
        let h = fields[0].parse::<u64>()?;
        let time = fields[1].parse::<i128>()?;
        let changed_hash = fields[2].parse::<bool>()?;
        let existing = history.iter().find(|(height, _)| *height == h);
        let valid = if let Some((_, stored_time)) = existing {
            *stored_time == time && !changed_hash
        } else {
            let prev = history.iter().rfind(|(height, _)| *height < h);
            let next = history.iter().find(|(height, _)| *height > h);
            header_time_in_order(prev.map(|p| p.1), time, next.map(|p| p.1))
        };
        let status = if valid { "accepted" } else { "conflict" };
        assert_eq!(status, fields[3], "{row}");
        let mut latest = Height::new(5, 30);
        let candidate = Height::new(5, h);
        let mut trace = "-".to_owned();
        if valid {
            let action = ConsensusUpdate::after_prune(latest, candidate, existing.is_some());
            if action == ConsensusUpdate::Advance {
                latest = candidate;
            }
            if action != ConsensusUpdate::Duplicate {
                trace = "client,consensus".to_owned();
                for (key, value) in consensus_metadata(candidate, Height::new(9, 64), 555) {
                    write!(trace, ",{}={}", hex::encode(key), hex::encode(value))?;
                }
            }
        }
        assert_eq!(host::height_string(latest), fields[4], "{row}");
        assert_eq!(trace, fields[5], "{row}");
    }
    Ok(())
}

#[test]
fn iteration_keys_are_exact_and_ordered_across_revisions() {
    let first = Height::new(4, u64::MAX);
    let second = Height::new(5, 1);
    assert!(iteration_key(first) < iteration_key(second));
    assert_eq!(
        ConsensusUpdate::after_prune(first, second, false),
        ConsensusUpdate::Advance
    );
    assert_eq!(
        ConsensusUpdate::after_prune(second, first, false),
        ConsensusUpdate::Insert
    );
    for height in [
        first,
        second,
        Height::default(),
        Height::new(u64::MAX, u64::MAX),
    ] {
        let mut key = iteration_key(height);
        assert_eq!(height_from_iteration_key(&key), Some(height));
        for end in 0..key.len() {
            assert_eq!(height_from_iteration_key(&key[..end]), None);
        }
        key[0] ^= 1;
        assert_eq!(height_from_iteration_key(&key), None);
        key[0] ^= 1;
        key.push(0);
        assert_eq!(height_from_iteration_key(&key), None);
    }
}
