//! Store keys and scalar values taken from the Go governance keepers.

use cosmos_sdk_store::{governance as gov, length_prefixed};
use cosmos_sdk_version::{SdkVersion, StoreLayout};
use std::{collections::BTreeMap, error::Error};

const START: i64 = 1_710_000_000;
const NANOS: i32 = 123_456_789;
const PROPOSAL: u64 = 0x0102_0304_0506_0708;

#[test]
fn proposal_indexes_and_queues_follow_every_go_keeper() -> Result<(), Box<dyn Error>> {
    let account = length_prefixed(&[0x11; 20])?;
    for &sdk in SdkVersion::SUPPORTED {
        let legacy = sdk.store_layout() == StoreLayout::Legacy;
        let mut actual = String::new();
        for (name, period) in [
            ("pending", 3600),
            ("activated", 7200),
            ("immediate", 7200),
            ("expedited", 1800),
        ] {
            if legacy && name == "expedited" {
                continue;
            }
            let mut records = BTreeMap::new();
            let queue = if name == "pending" {
                gov::INACTIVE_QUEUE
            } else {
                if let Some(index) = gov::voting_period(sdk, PROPOSAL) {
                    records.insert(index.to_vec(), "01".to_owned());
                }
                gov::ACTIVE_QUEUE
            };
            if let Some(key) = gov::params(sdk) {
                records.insert(key.to_vec(), "-".to_owned());
            }
            records.insert(gov::proposal(PROPOSAL).to_vec(), "-".to_owned());
            records.insert(gov::deposit(PROPOSAL, &account), "-".to_owned());
            records.insert(
                vec![gov::PROPOSAL_ID],
                hex::encode((PROPOSAL + 1).to_be_bytes()),
            );
            records.insert(
                gov::queue_key(queue, START + period, NANOS, PROPOSAL),
                hex::encode(PROPOSAL.to_be_bytes()),
            );
            for (key, value) in records {
                use std::fmt::Write as _;
                writeln!(actual, "{name}\t{}\t{value}", hex::encode(key))?;
            }
        }
        let expected = if legacy {
            include_str!("fixtures/governance-legacy.tsv")
        } else {
            include_str!("fixtures/governance.tsv")
        };
        assert_eq!(actual, expected, "{sdk:?}");
    }
    Ok(())
}

#[test]
fn queue_cutoff_includes_the_last_id_at_the_exact_nanosecond() -> Result<(), Box<dyn Error>> {
    for prefix in [gov::ACTIVE_QUEUE, gov::INACTIVE_QUEUE] {
        let last = gov::queue_key(prefix, START, NANOS, u64::MAX);
        let next = gov::queue_key(prefix, START, NANOS + 1, 0);
        let end = gov::queue_end(prefix, START, NANOS).ok_or("missing prefix end")?;
        assert!(last < end);
        assert!(next >= end);
    }
    Ok(())
}
