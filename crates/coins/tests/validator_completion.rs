//! Traces of `UnbondAllMatureValidators`, including intermediate queue writes.

use cosmos_sdk_coins::staking::{ValidatorQueue, ValidatorStep};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn queue_writes_match_the_go_keepers() -> Result<(), Box<dyn std::error::Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let queue = ValidatorQueue::for_sdk(sdk);
        let cases = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/validator-completion-legacy.tsv")
        } else {
            include_str!("fixtures/validator-completion.tsv")
        };
        assert_eq!(cases.lines().count(), 10);
        for line in cases.lines() {
            let mut fields = line.split('\t');
            let batch = fields.next().ok_or("missing batch")?;
            let mut left: Vec<_> = (1..=batch.len()).collect();
            let mut writes = Vec::new();
            for (i, kind) in batch.bytes().enumerate() {
                let id = u64::try_from(i)?;
                let indexes = [100 + id, 10 + id];
                let ids = if kind == b'p' {
                    &[][..]
                } else {
                    indexes.as_slice()
                };
                let Some(completion) = queue.completion(i64::from(kind == b'h'), ids) else {
                    continue;
                };
                let op = i + 1;
                for step in completion.steps(kind == b'z') {
                    writes.push(match step {
                        ValidatorStep::DeleteIndex(id) => format!("del-id{id}"),
                        ValidatorStep::StoreUnbonded => format!("set-v{op}"),
                        ValidatorStep::RemoveValidator => format!("del-v{op}"),
                        ValidatorStep::Dequeue => {
                            left.retain(|n| *n != op);
                            if left.is_empty() {
                                "del-queue"
                            } else {
                                "set-queue"
                            }
                            .to_owned()
                        }
                    });
                }
            }
            if queue == ValidatorQueue::WholeBatch {
                left.clear();
                writes.push("del-queue".into());
            }
            let remaining = left
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let actual = format!("{batch}\t[{}]\t[{remaining}]", writes.join(","));
            assert_eq!(actual, line, "{sdk:?}");
        }
    }
    Ok(())
}

#[test]
fn a_negative_hold_count_is_still_nonzero() {
    let queue = ValidatorQueue::for_sdk(SdkVersion::OsmosisV0_50_14V30);
    assert!(queue.completion(-1, &[]).is_none());
}
