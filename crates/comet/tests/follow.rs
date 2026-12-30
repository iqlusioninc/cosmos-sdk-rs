//! Signed steps from the osmosis-rs 79,255,001 and 79,255,752 RPC recordings.
//! The checkpoint and historical clock are independent of the source.

use std::cell::Cell;

use anyhow::{Context as _, Result};
use cosmos_sdk_comet::chain::{Config, Follower, Network, Time};
use cosmos_sdk_comet::source::Source;
use serde_json::{Value, json};

const HEIGHT: i64 = 79_255_001;
const TRUSTED: &str = "F4E4400B99D87B4A9B3821EDDEB27558AAADCBA48A5C55EFC1300B204FAB229A";
const NOW: Time = Time {
    seconds: 1_798_383_660,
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

const ROTATION: &str = "25FC1457A5FA640CFF7F2ED15A6600E14B1322DE4C33F47EF45FAC833C3178A9";

#[test]
fn replay_only_needs_a_new_set_when_the_trusted_commitment_changes() -> Result<()> {
    // Selected RPC replies from osmosis-rs delegate-79255752.json. This recording
    // omits both unchanged validator sets and both empty block_results replies.
    let source = Recording(serde_json::from_str(include_str!(
        "fixtures/rotation-79255752.json"
    ))?);
    let mut follower = Follower::for_replay(
        OSMOSIS,
        &source,
        79_255_752,
        &hex::decode(ROTATION)?,
        CONFIG,
    )?;
    let first = follower.advance(&source, NOW)?;
    assert_eq!(first.height, 79_255_753);
    assert_eq!(first.previous_results(), []);
    assert_eq!(first.previous_events(), []);
    assert!(
        first
            .last_validators
            .validators
            .iter()
            .all(|v| v.proposer_priority == 0)
    );

    let mut forged = Recording(source.0.clone());
    forged.0["/block_results?height=79255753"]["txs_results"][0]["gas_used"] = json!("999");
    assert!(follower.advance(&forged, NOW).is_err());
    assert_eq!(follower.trusted_header()?.height, first.height);

    let second = follower.advance(&source, NOW)?;
    assert_eq!(second.height, 79_255_754);
    assert_eq!(second.previous_results().len(), 5);
    assert!(
        second
            .previous_results()
            .iter()
            .all(|r| r.events.is_empty())
    );
    assert_eq!(second.previous_events(), []);
    assert_eq!(first.last_validators, second.last_validators);

    let mut stale = Recording(source.0.clone());
    let path = "/validators?height=79255755&page=1&per_page=100";
    stale.0[path]["validators"] =
        source.0["/validators?height=79255752&page=1&per_page=100"]["validators"].clone();
    assert!(follower.advance(&stale, NOW).is_err());
    assert_eq!(follower.trusted_header()?.height, second.height);
    // Rejecting the stale reply must preserve the authenticated set too.
    let before = follower.trusted_validators().hash();
    assert_eq!(before, second.block.header.validators_hash);
    let third = follower.advance(&source, NOW)?;
    assert_eq!(third.height, 79_255_755);
    assert_eq!(third.last_validators.hash(), before);
    let current = follower.trusted_validators();
    assert_ne!(current.hash(), before);
    assert_eq!(current.hash(), third.block.header.validators_hash);
    assert_eq!(current.hash(), second.block.header.next_validators_hash);
    assert_eq!(
        Some(current),
        follower.trusted_block().validator_set.as_ref()
    );
    assert_eq!(
        hex::encode_upper(&third.hash),
        "E221821945D7706032D925FF0878E207B91FFF33CAD524FED066EAEDBA8F2C73"
    );
    assert_eq!(third.previous_results(), []);
    Ok(())
}

#[test]
fn replay_still_verifies_every_commit_block_and_consensus_change() -> Result<()> {
    let source = Recording::load()?;
    let mut follower =
        Follower::for_replay(OSMOSIS, &source, HEIGHT, &hex::decode(TRUSTED)?, CONFIG)?;
    // Missing data cannot advance trust, even on a cache hit.
    for path in [
        "/commit?height=79255002",
        "/block?height=79255002",
        "/block_results?height=79255001",
        "/consensus_params?height=79255002",
    ] {
        let mut bad = Recording::load()?;
        bad.0.as_object_mut().context("recording")?.remove(path);
        assert!(follower.advance(&bad, NOW).is_err());
        assert_eq!(follower.trusted_header()?.height, HEIGHT);
    }
    let mut bad = Recording::load()?;
    bad.0["/commit?height=79255002"]["signed_header"]["commit"]["signatures"] = json!([]);
    assert!(follower.advance(&bad, NOW).is_err());
    assert_eq!(follower.trusted_header()?.height, HEIGHT);
    let mut good = Recording::load()?;
    good.0
        .as_object_mut()
        .context("recording")?
        .remove("/validators?height=79255002&page=1&per_page=100");
    let verified = follower.advance(&good, NOW)?;
    assert_eq!(verified.previous_results()[0].gas_used, 245_911);
    assert_eq!(verified.height, HEIGHT + 1);
    Ok(())
}

#[test]
fn sync_can_verify_a_commit_and_reuse_its_exact_block_parts() -> Result<()> {
    let mut source = Recording::load()?;
    let mut follower = start(&source)?;
    let anchor = follower.trusted_block();
    assert_eq!(anchor.header(), Some(follower.trusted_header()?));
    let step = follower.advance(&source, NOW)?;
    let next = follower.trusted_block();
    let signed = cosmos_sdk_comet::source::signed_header(&source, step.height)?;
    assert_eq!(next.signed_header.as_ref(), Some(&signed));
    let id = &signed.commit.context("missing commit")?.block_id;
    let (raw, parts) = cosmos_sdk_comet::chain::signed_block(&source, step.height, id)?;
    assert_eq!(raw, step.block);
    assert!(parts.is_complete());
    assert_eq!(parts.header(), id.part_set_header);
    let mut wrong = id.clone();
    wrong.hash[0] ^= 1;
    assert!(cosmos_sdk_comet::chain::signed_block(&source, step.height, &wrong).is_err());
    let mut wrong = id.clone();
    wrong.part_set_header.hash[0] ^= 1;
    source.0["/block?height=79255002"]["block_id"]["parts"]["hash"] =
        json!(hex::encode_upper(&wrong.part_set_header.hash));
    assert!(cosmos_sdk_comet::chain::signed_block(&source, step.height, &wrong).is_err());
    assert_eq!(follower.trusted_header()?.height, step.height);
    assert_eq!(anchor.header().context("anchor")?.height, HEIGHT);
    Ok(())
}

#[test]
fn a_commit_read_checks_both_heights_without_requesting_validators() -> Result<()> {
    use cosmos_sdk_comet::source::signed_header;
    let recorded = Recording::load()?;
    let path = "/commit?height=79255002";
    let mut source = Recording(json!({(path):recorded.0[path]}));
    signed_header(&source, HEIGHT + 1)?;
    for key in ["commit", "header"] {
        let height = &mut source.0[path]["signed_header"][key]["height"];
        *height = json!(HEIGHT.to_string());
        assert!(signed_header(&source, HEIGHT + 1).is_err());
        source.0[path] = recorded.0[path].clone();
    }
    Ok(())
}

#[test]
fn transaction_roots_match_cometbft_in_gaia_and_osmosis() -> Result<()> {
    let mut cases = 0;
    for line in include_str!("fixtures/roots.tsv").lines() {
        let (input, expected) = line.split_once('\t').context("invalid Go vector")?;
        let txs = input
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|s| {
                Ok(hex::decode(
                    s.strip_prefix("0x").context("bad transaction")?,
                )?)
            })
            .collect::<Result<Vec<_>>>()?;
        let root = cosmos_sdk_comet::chain::data_hash(txs.iter().map(Vec::as_slice));
        assert_eq!(hex::encode(root), expected, "{input}");
        cases += 1;
    }
    assert_eq!(cases, 7);
    Ok(())
}

#[test]
fn go_base64_decoding_of_transaction_results() -> Result<()> {
    use cosmos_sdk_comet::source::tx_results;
    let results = |data: Value| {
        tx_results(
            &|_: &str| Ok(json!({"height":"1", "txs_results":[{"data":data}]})),
            1,
        )
    };
    assert_eq!(results(json!("Z\rh=\n="))?[0].data, b"f");
    assert_eq!(results(Value::Null)?[0].data, b"");
    assert!(results(json!(42)).is_err());
    for (value, offset) in [("Zg", 0), ("-_8=", 0), ("Zg==\r\n!", 6), ("Zg=\n!", 3)] {
        let error = results(json!(value))
            .err()
            .context("accepted invalid data")?;
        assert_eq!(
            error.to_string(),
            format!("illegal base64 data at input byte {offset}")
        );
    }
    Ok(())
}
