//! Status and the ICS-07 fields compared and retained by three real Go keepers.

use cosmos_sdk_ibc::{
    Height,
    tendermint::{self, ClientStatus, RecoveryState},
};

const HOUR: i128 = 3_600_000_000_000;
const LATEST: Height = Height::new(1, 8);
const REPLACEMENT: Height = Height::new(2, 1);

fn client(path: &[String]) -> RecoveryState<'_, u8, i128> {
    RecoveryState {
        chain_id: "source-1",
        trust_level: (1, 3),
        trusting_period: HOUR,
        unbonding_period_ns: 2 * HOUR,
        max_clock_drift_ns: 60_000_000_000,
        frozen_height: Height::default(),
        latest_height: LATEST,
        proof_specs: &[1, 2],
        upgrade_path: path,
        allow_update_after_expiry: false,
        allow_update_after_misbehaviour: false,
    }
}

fn matching(field: &str) -> Result<bool, &'static str> {
    let path = [String::from("upgrade"), String::from("state")];
    let reversed = [path[1].clone(), path[0].clone()];
    let mut other = client(&path);
    match field {
        "identical" => {}
        "chain" => other.chain_id = "new-2",
        "frozen" => other.frozen_height = LATEST,
        "latest" => other.latest_height = REPLACEMENT,
        "trusting" => other.trusting_period += 1,
        "expiry-flag" => other.allow_update_after_expiry = true,
        "misbehaviour-flag" => other.allow_update_after_misbehaviour = true,
        "trust-numerator" => other.trust_level.0 += 1,
        "trust-denominator" => other.trust_level.1 += 1,
        "unbonding" => other.unbonding_period_ns += 1,
        "clock" => other.max_clock_drift_ns += 1,
        "proof-count" => other.proof_specs = &[1],
        "proof-order" => other.proof_specs = &[2, 1],
        "upgrade-count" => other.upgrade_path = &path[..1],
        "upgrade-order" => other.upgrade_path = &reversed,
        _ => return Err("unexpected field"),
    }
    Ok(client(&path).recovered(other).is_some())
}

fn recovered(frozen: bool) -> Result<String, &'static str> {
    let mut subject = client(&[]);
    subject.allow_update_after_expiry = true;
    if frozen {
        subject.frozen_height = LATEST;
    }
    let mut sub = client(&[]);
    sub.chain_id = "new-2";
    sub.latest_height = REPLACEMENT;
    sub.trusting_period += 1;
    sub.allow_update_after_misbehaviour = true;
    let result = subject.recovered(sub).ok_or("matching clients")?;
    Ok(format!(
        "{}\t{}\t{}\t{}\t{}\t{}",
        result.chain_id,
        result.latest_height,
        result.trusting_period,
        result.frozen_height,
        result.allow_update_after_expiry,
        result.allow_update_after_misbehaviour
    ))
}

#[test]
fn client_status_and_recovery_match_go() -> Result<(), &'static str> {
    let rows = include_str!("client-status.tsv");
    assert_eq!(rows.lines().count(), 32);
    for line in rows.lines() {
        let cells: Vec<_> = line.split('\t').collect();
        match cells.as_slice() {
            ["status", frozen, age, expected] => {
                let frozen: Height = frozen.parse().map_err(|_| "invalid height")?;
                let age: i128 = age.parse().map_err(|_| "invalid age")?;
                let now = 4 * HOUR;
                let mut reads = 0;
                let result = tendermint::status(frozen, HOUR, now, || {
                    reads += 1;
                    Ok::<_, &str>((age >= 0).then_some(now - age))
                })?;
                assert_eq!(reads, usize::from(frozen.is_zero()));
                assert_eq!(result.as_str(), *expected, "{line}");
                if let ClientStatus::Active { trusted_ns } = result {
                    assert_eq!(trusted_ns, now - age);
                }
            }
            ["matching", field, expected] => {
                assert_eq!(matching(field)?.to_string(), *expected, "{line}");
            }
            ["recovered", frozen, expected @ ..] => assert_eq!(
                recovered(frozen.parse().map_err(|_| "invalid flag")?)?,
                expected.join("\t"),
                "{line}"
            ),
            _ => return Err("unexpected row"),
        }
    }
    Ok(())
}

#[test]
fn failed_consensus_read_is_distinct_from_missing_state() {
    assert_eq!(
        tendermint::status(Height::default(), HOUR, 0, || Err("read failed")),
        Err("read failed")
    );
}
