//! Operator matching in the staking keeper's `DeleteValidatorQueue`.
use cosmos_sdk_coins::staking::ValidatorQueue;
use cosmos_sdk_types::address::bech32::Codec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn queue_deletions_match_go_across_sdk_releases() {
    for (sdk, rows) in [
        (
            SdkVersion::Celestia(CelestiaSdk::V0_46),
            include_str!("fixtures/dequeue-legacy.tsv"),
        ),
        (
            SdkVersion::Celestia(CelestiaSdk::V0_52_12),
            include_str!("fixtures/dequeue.tsv"),
        ),
        (
            SdkVersion::OsmosisV0_50_14V30,
            include_str!("fixtures/dequeue.tsv"),
        ),
        (
            SdkVersion::UpstreamV0_53_9,
            include_str!("fixtures/dequeue.tsv"),
        ),
    ] {
        let queue = ValidatorQueue::for_sdk(sdk);
        let mut count = 0;
        for row in rows.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            assert_eq!(fields.len(), 3);
            let addresses = fields[1]
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            let kept = queue.remove_operator(addresses, fields[0], |s| {
                assert_ne!(queue, ValidatorQueue::WholeBatch);
                Codec::Auth("cosmosvaloper").decode(s.as_bytes())
            });
            let actual = kept.map_or_else(
                |_| "error".to_owned(),
                |kept| {
                    if kept.is_empty() {
                        "delete".to_owned()
                    } else {
                        kept.join(",")
                    }
                },
            );
            assert_eq!(actual, fields[2], "{sdk:?} {row}");
            count += 1;
        }
        assert_eq!(count, 24);
    }
}

#[test]
fn modern_queues_check_target_then_entries_in_order() {
    let mut seen = Vec::new();
    let result = ValidatorQueue::PerAddress.remove_operator(
        vec!["a".into(), "B".into(), "bad".into(), "later".into()],
        "b",
        |operator| {
            seen.push(operator.to_owned());
            if operator == "bad" {
                return Err("invalid operator");
            }
            Ok(operator.to_lowercase().into_bytes())
        },
    );
    assert_eq!(result, Err("invalid operator"));
    assert_eq!(seen, ["b", "a", "B", "bad"]);
}
