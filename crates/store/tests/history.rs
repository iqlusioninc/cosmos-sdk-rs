//! Compare access order and the new validator order with `TrackHistoricalInfo`.

use cosmos_sdk_store::staking::{prune_history, sort_historical_validators};
use cosmos_sdk_version::StoreLayout;
use std::collections::BTreeSet;

#[test]
fn pruning_and_power_ties_match_both_keepers() -> Result<(), Box<dyn std::error::Error>> {
    for (layout, cases) in [
        (
            StoreLayout::Collections,
            include_str!("fixtures/history.tsv"),
        ),
        (
            StoreLayout::Legacy,
            include_str!("fixtures/history-legacy.tsv"),
        ),
    ] {
        assert_eq!(cases.lines().count(), 9);
        for case in cases.lines() {
            let fields = case.split('\t').collect::<Vec<_>>();
            let [height, keep, prior, expected, want_order, ranks] = fields.as_slice() else {
                return Err("malformed history fixture".into());
            };
            let mut stored = prior
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::parse::<i64>)
                .collect::<Result<BTreeSet<_>, _>>()?;
            let mut trace = Vec::new();
            let target = prune_history(layout, height.parse()?, keep.parse()?, |i, key| {
                trace.push(format!("get:{}", hex::encode(key)));
                let found = stored.remove(&i);
                if found {
                    trace.push(format!("del:{}", hex::encode(key)));
                }
                Ok::<_, std::convert::Infallible>(found)
            })?;
            let mut order = Vec::new();
            if let Some(key) = target {
                trace.push(format!("set:{}", hex::encode(key)));
                let mut validators = Vec::new();
                for (i, rank) in ranks.split(',').enumerate() {
                    let (power, addr) = rank.split_once(':').ok_or("bad rank")?;
                    validators.push((power.parse::<i64>()?, hex::decode(addr)?, i));
                }
                sort_historical_validators(&mut validators, |v| (v.0, &v.1));
                order.extend(validators.into_iter().map(|v| v.2.to_string()));
            }
            assert_eq!(trace.join(","), *expected);
            assert_eq!(order.join(","), *want_order);
        }
    }
    Ok(())
}

#[test]
fn storage_errors_stop_before_writing_or_reading_another_height() {
    let mut visits = Vec::new();
    let result = prune_history(StoreLayout::Collections, 51, 10, |h, _| {
        visits.push(h);
        if h == 40 {
            return Err("storage");
        }
        Ok(true)
    });
    assert_eq!(result, Err("storage"));
    assert_eq!(visits, [41, 40]);
}
