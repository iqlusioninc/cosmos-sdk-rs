//! Compare expiry, ordered deletions and the subsequent update with ibc-go.
use cosmos_sdk_ibc::Height;
use cosmos_sdk_ibc::tendermint::{ConsensusKeys, ConsensusUpdate, is_expired};

#[test]
fn prune_only_the_oldest_before_checking_the_candidate() -> Result<(), Box<dyn std::error::Error>> {
    let traces = include_str!("pruning.tsv");
    assert_eq!(traces.lines().count(), 18);
    let oldest = Height::new(5, 10);
    let tip = Height::new(5, 30);
    for line in traces.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [height, now, expired, latest, count, removals] = fields.as_slice() else {
            return Err("malformed pruning trace".into());
        };
        let candidate = Height::new(5, height.parse()?);
        let prune = is_expired(100, 50, now.parse()?);
        assert_eq!(prune, expired.parse::<bool>()?);
        let keys = ConsensusKeys::new("07-tendermint-9", oldest);
        if prune {
            let actual = keys.deletion_order().map(hex::encode);
            assert_eq!(actual.join(","), *removals);
        } else {
            assert_eq!(*removals, "-");
        }
        let stored = candidate == tip || (candidate == oldest && !prune);
        let (next, writes) = match ConsensusUpdate::after_prune(tip, candidate, stored) {
            ConsensusUpdate::Duplicate => (tip, 0),
            ConsensusUpdate::Insert => (tip, 5),
            ConsensusUpdate::Advance => (candidate, 5),
        };
        assert_eq!(next.to_string(), *latest);
        assert_eq!(writes, count.parse::<u32>()?);
    }
    Ok(())
}

#[test]
fn compare_deadlines_across_the_epoch_and_at_integer_limits() {
    assert!(is_expired(-100, 50, -50));
    assert!(!is_expired(-100, 50, -51));
    assert!(!is_expired(i128::MAX, 1, i128::MAX));
    assert!(is_expired(i128::MIN, -1, i128::MIN));
}
