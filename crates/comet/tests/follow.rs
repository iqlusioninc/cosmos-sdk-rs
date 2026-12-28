//! One adjacent step from the osmosis-rs 79,255,001 RPC recording.
//! The checkpoint and historical clock are independent of the source.

use std::cell::Cell;

use anyhow::{Context as _, Result};
use cosmos_sdk_comet::chain::{Config, Follower, Network, Time};
use cosmos_sdk_comet::source::Source;
use serde_json::{Value, json};

const HEIGHT: i64 = 79_255_001;
const TRUSTED: &str = "F4E4400B99D87B4A9B3821EDDEB27558AAADCBA48A5C55EFC1300B204FAB229A";
const NOW: Time = Time {
    seconds: 1_798_380_060,
    nanos: 0,
};
const DAY: i64 = 86_400_000_000_000;
const OSMOSIS: Network<'static> = Network {
    chain_id: "osmosis-1",
    unbonding_period_ns: 14 * DAY,
};
const CONFIG: Config = Config {
    trusting_period_ns: 7 * DAY,
    max_clock_drift_ns: 10_000_000_000,
};

struct Recording(Value);

impl Recording {
    fn load() -> Result<Self> {
        Ok(Self(serde_json::from_str(include_str!(
            "fixtures/osmosis-79255001.json"
        ))?))
    }
}

impl Source for Recording {
    fn get(&self, path: &str) -> Result<Value> {
        self.0
            .get(path)
            .cloned()
            .with_context(|| format!("unrecorded request {path}"))
    }
}

fn start(source: &Recording) -> Result<Follower> {
    Follower::for_network(OSMOSIS, source, HEIGHT, &hex::decode(TRUSTED)?, CONFIG)
}

#[test]
fn a_valid_step_authenticates_the_previous_result() -> Result<()> {
    let mut source = Recording::load()?;
    let mut follower = start(&source)?;
    source.0["/block_results?height=79255001"]["finalize_block_events"] =
        json!([{"type":"diagnostic"}]);
    let verified = follower.advance(&source, NOW)?;
    assert_eq!(verified.height, HEIGHT + 1);
    assert_eq!(
        hex::encode_upper(&verified.hash),
        "9153F779146EF4C4629C4EE329EC260FBB267038EACDEFF4FC3AD7D2AD636BB8"
    );
    assert_eq!(
        hex::encode_upper(&verified.app_hash),
        "5B036FBB95E088E12D9434D6236845B77771A894BA476B40CA4E4CAA2F7523BA"
    );
    assert_eq!(verified.previous_results()[0].gas_used, 245_911);
    assert_eq!(verified.previous_events()[0].r#type, "diagnostic");
    assert_eq!(follower.trusted_header()?.height, HEIGHT + 1);
    Ok(())
}

#[test]
fn a_failed_provider_can_be_replaced_at_the_same_height() -> Result<()> {
    let good = Recording::load()?;
    let mut follower = start(&good)?;
    for (path, pointer, bad) in [
        (
            "/block_results?height=79255001",
            "/txs_results/0/gas_used",
            json!("245912"),
        ),
        ("/block?height=79255002", "/block_id/parts/total", json!(2)),
        (
            "/validators?height=79255002&page=1&per_page=100",
            "/block_height",
            json!("79255001"),
        ),
        (
            "/consensus_params?height=79255002",
            "/block_height",
            json!("79255001"),
        ),
    ] {
        let mut provider = Recording::load()?;
        *provider.0[path]
            .pointer_mut(pointer)
            .context("missing field")? = bad;
        assert!(follower.advance(&provider, NOW).is_err());
        assert_eq!(follower.trusted_header()?.height, HEIGHT);
    }
    follower.advance(&good, NOW)?;
    assert_eq!(follower.trusted_header()?.height, HEIGHT + 1);
    Ok(())
}

#[test]
fn application_supplies_chain_identity_and_trust_policy() -> Result<()> {
    let calls = Cell::new(0);
    let source = |_: &str| {
        calls.set(calls.get() + 1);
        Ok(Value::Null)
    };
    let hash = hex::decode(TRUSTED)?;
    for period in [0, -1, 14 * DAY] {
        let settings = Config {
            trusting_period_ns: period,
            ..CONFIG
        };
        assert!(Follower::for_network(OSMOSIS, &source, HEIGHT, &hash, settings).is_err());
    }
    assert_eq!(calls.get(), 0);
    let wrong = Network {
        chain_id: "cosmoshub-4",
        ..OSMOSIS
    };
    let data = Recording::load()?;
    assert!(Follower::for_network(wrong, &data, HEIGHT, &hash, CONFIG).is_err());
    assert!(Follower::for_network(OSMOSIS, &data, HEIGHT, &[0; 32], CONFIG).is_err());
    Ok(())
}

#[test]
fn supplemental_reads_require_the_requested_height() -> Result<()> {
    use cosmos_sdk_comet::source::{block, block_events, tx_results};

    let mut source = Recording::load()?;
    let result = &mut source.0["/block_results?height=79255001"];
    result["height"] = json!(HEIGHT + 1);
    assert!(tx_results(&source, HEIGHT).is_err());
    assert!(block_events(&source, HEIGHT).is_err());
    source.0["/block?height=79255002"]["block"]["header"]["height"] = json!(HEIGHT.to_string());
    assert!(block(&source, HEIGHT + 1).is_err());
    Ok(())
}
