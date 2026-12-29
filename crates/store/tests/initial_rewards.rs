//! Verify the byte representation and order of all four distribution hook writes.

use cosmos_sdk_store::{distribution, length_prefixed};

#[test]
fn validator_reward_initialization_matches_the_go_hook() -> Result<(), Box<dyn std::error::Error>> {
    let traces = include_str!("fixtures/initial-rewards.tsv");
    assert_eq!(traces.lines().count(), 3);
    for trace in traces.lines() {
        let (operator, expected) = trace.split_once('\t').ok_or("missing store trace")?;
        let field = length_prefixed(&hex::decode(operator)?)?;
        let writes = distribution::initial_validator_rewards(&field);
        let ordered =
            writes.map(|(key, value)| format!("{}={}", hex::encode(key), hex::encode(value)));
        assert_eq!(ordered.join(","), expected);
    }
    Ok(())
}
