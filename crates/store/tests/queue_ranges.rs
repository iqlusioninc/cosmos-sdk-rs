//! Staking iterator bounds captured from all ten SDK keepers.

use cosmos_sdk_store::staking::{MaturityQueue, ValidatorQueueKey};

#[test]
fn matches_keeper_iterators() -> Result<(), Box<dyn std::error::Error>> {
    let rows = include_str!("fixtures/queue-bounds.tsv");
    assert_eq!(rows.lines().count(), 18);
    for row in rows.lines() {
        let [kind, timestamp, height, start, end]: [&str; 5] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "expected five fields")?;
        let height = height.parse()?;
        let time = timestamp.as_bytes();
        let queue = match kind {
            "unbonding" => MaturityQueue::Unbondings,
            "redelegation" => MaturityQueue::Redelegations,
            "validator" => MaturityQueue::Validators { height },
            _ => return Err("unknown queue".into()),
        };
        let range = queue.range(time);
        assert_eq!(range.start, hex::decode(start)?);
        assert_eq!(range.end, hex::decode(end)?);
        let mut cutoff = range.end.clone();
        assert_eq!(cutoff.pop(), Some(0));
        assert!(range.contains(&cutoff));
        assert!(!range.contains(&range.end));
        if kind == "validator" {
            let scheduled = ValidatorQueueKey::parse(&cutoff).ok_or("invalid validator key")?;
            assert!(scheduled.is_mature(time, height));
        }
    }
    Ok(())
}
