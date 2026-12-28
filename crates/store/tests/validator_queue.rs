//! Staking validator completion keys and ordering.
use cosmos_sdk_store::staking::{self, ValidatorQueueKey};

const NOW: &[u8] = b"2026-12-27T16:01:46.360704710";
const HEIGHT: i64 = 79_263_517;

#[test]
fn validator_queue_matches_all_go_releases() -> Result<(), Box<dyn std::error::Error>> {
    let cases = include_str!("fixtures/validator-queue.tsv");
    assert_eq!(cases.lines().count(), 30);
    for line in cases.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [stamp, height, raw, ready] = fields.as_slice() else {
            return Err("malformed row".into());
        };
        let key = hex::decode(raw)?;
        let height = height.parse::<i64>()?;
        assert_eq!(staking::validator_queue(stamp.as_bytes(), height), key);
        let entry = ValidatorQueueKey::parse(&key).ok_or("invalid queue key")?;
        assert_eq!(entry.time, stamp.as_bytes());
        assert_eq!(entry.height, height);
        assert_eq!(entry.is_mature(NOW, HEIGHT), ready.parse::<bool>()?);
    }
    Ok(())
}

#[test]
fn validator_queue_rejects_partial_or_malformed_keys() {
    let mut key = staking::validator_queue(NOW, HEIGHT);
    for n in 0..key.len() {
        assert!(ValidatorQueueKey::parse(&key[..n]).is_none());
    }
    key.push(0);
    assert!(ValidatorQueueKey::parse(&key).is_none());
    key.pop();
    key[0] = staking::REDELEGATION_QUEUE;
    assert!(ValidatorQueueKey::parse(&key).is_none());
    key[0] = staking::VALIDATOR_QUEUE;
    key[9] = b'x';
    assert!(ValidatorQueueKey::parse(&key).is_none());
    key[9] = b'2';
    key[1..9].fill(0xff);
    assert!(ValidatorQueueKey::parse(&key).is_none());
}
