//! Unbonding and redelegation completion against each SDK keeper.

use cosmos_sdk_store::staking::{self, EntryStep};
use cosmos_sdk_version::{SdkVersion, StoreLayout};

#[derive(Debug)]
struct Entry<'a> {
    height: u64,
    mode: &'a str,
}

#[test]
fn both_queues_match_the_keepers_index_order_payments_and_survivors() -> Result<(), &'static str> {
    for &version in SdkVersion::SUPPORTED {
        let layout = version.store_layout();
        let fixture = match layout {
            StoreLayout::Legacy => include_str!("fixtures/entries-legacy.tsv"),
            StoreLayout::Collections => include_str!("fixtures/entries.tsv"),
        };
        assert_eq!(fixture.lines().count(), 18);
        for line in fixture.lines() {
            let columns: Vec<_> = line.split('\t').collect();
            let [kind, batch, trace, remaining, total] = columns.as_slice() else {
                return Err("bad completion fixture");
            };
            let mut entries: Vec<_> = (1_u64..)
                .zip(batch.split(','))
                .map(|(height, mode)| Entry { height, mode })
                .collect();
            let mut steps = Vec::new();
            let mut sum = 0;
            for step in staking::completion_steps(
                layout,
                &mut entries,
                5,
                |e| {
                    (
                        match e.mode {
                            "past" => 4,
                            "future" => 6,
                            _ => 5,
                        },
                        i64::from(e.mode == "hold"),
                    )
                },
                |e| e.height + 40,
            ) {
                match step {
                    EntryStep::DeleteIndex(id) => {
                        steps.push(format!("del:{}", hex::encode(staking::unbonding_index(id))));
                    }
                    EntryStep::Settle(e) if e.mode != "zero" => {
                        sum += e.height;
                        if *kind == "withdraw" {
                            steps.push(format!("pay:{}", e.height));
                        }
                    }
                    EntryStep::Settle(_) => {}
                }
            }
            assert_eq!(steps.join(","), *trace, "{version:?} {line}");
            let heights: Vec<_> = entries.iter().map(|e| e.height.to_string()).collect();
            assert_eq!(heights.join(","), *remaining, "{version:?} {line}");
            assert_eq!(sum.to_string(), *total, "{version:?} {line}");
        }
    }
    Ok(())
}

#[test]
fn no_index_read_for_legacy_or_held_entries() {
    let mut entries = vec![(1_i128, 1_i64)];
    let due: Vec<_> = staking::completion_steps(
        StoreLayout::Collections,
        &mut entries,
        1,
        |e| *e,
        |_| unreachable!(),
    )
    .collect();
    assert_eq!(due.len(), 0);
    let due: Vec<_> = staking::completion_steps(
        StoreLayout::Legacy,
        &mut entries,
        1,
        |e| *e,
        |_| unreachable!(),
    )
    .collect();
    assert_eq!(due, [EntryStep::Settle((1, 1))]);
    assert_eq!(entries.len(), 0);
}
