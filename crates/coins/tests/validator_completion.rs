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

#[test]
fn validator_removal_uses_the_go_index_order() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_coins::staking::{BondStatus, check_removal};
    use cosmos_sdk_math::Int;
    use cosmos_sdk_store::{address_key, length_prefixed, slashing, staking};
    use std::fmt::Write;

    fn decode(raw: &str) -> Result<Vec<u8>, std::num::ParseIntError> {
        assert_eq!(raw.len(), 40);
        (0..raw.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&raw[i..i + 2], 16))
            .collect()
    }
    fn encode(bytes: &[u8]) -> Result<String, std::fmt::Error> {
        let mut text = String::new();
        for b in bytes {
            write!(&mut text, "{b:02x}")?;
        }
        Ok(text)
    }
    let cases = include_str!("fixtures/validator-removal.tsv");
    assert_eq!(cases.lines().count(), 8);
    for line in cases.lines() {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 9);
        let operator = length_prefixed(&decode(row[0])?)?;
        let cons = length_prefixed(&decode(row[1])?)?;
        let present: bool = row[2].parse()?;
        let status = BondStatus::from_i32(row[3].parse()?);
        let tokens = Int::from_u64(row[4].parse()?);
        let mut writes = Vec::new();
        let mut outcome = "ok";
        if present {
            match check_removal(status, &tokens) {
                Ok(()) => staking::delete_validator(
                    &operator,
                    &cons,
                    || Ok(0),
                    |key| {
                        writes.push(format!("del:{}", encode(&key)?));
                        Ok::<_, std::fmt::Error>(())
                    },
                )?,
                Err(reason) => outcome = reason.message(),
            }
        }
        assert_eq!(outcome, row[5]);
        assert_eq!(format!("[{}]", writes.join(",")), row[6]);
        assert_eq!(encode(&address_key(slashing::SIGNING_INFO, &cons))?, row[7]);
        assert_eq!(encode(&address_key(slashing::ADDR_PUBKEY, &cons))?, row[8]);
    }
    Ok(())
}

#[test]
fn failed_index_deletion_does_not_request_power() {
    let mut power_calls = 0;
    let mut deletes = 0;
    let result = cosmos_sdk_store::staking::delete_validator(
        &[1, 2],
        &[1, 3],
        || {
            power_calls += 1;
            Ok(0)
        },
        |_| {
            deletes += 1;
            if deletes == 2 { Err("index") } else { Ok(()) }
        },
    );
    assert_eq!(result, Err("index"));
    assert_eq!(power_calls, 0);
    assert_eq!(deletes, 2);
}
