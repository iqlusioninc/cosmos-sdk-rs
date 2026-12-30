//! Sources of `CometBFT` JSON-RPC results. Nothing a source returns is trusted.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use ctypes::proto::abci::{Event, EventAttribute, ExecTxResult};
use ctypes::{Block, BlockId, ConsensusParams, LightBlock, SignedHeader, ValidatorSet};
use light::http::{
    block_from_json, commit_from_json, consensus_params_from_json, header_from_json,
    validator_from_json,
};
use serde_json::Value;

/// Validators requested per page (`CometBFT`'s maximum).
const VALIDATORS_PER_PAGE: usize = 100;
/// Pages read before giving up: 10,000 validators.
const VALIDATOR_PAGES_MAX: usize = 100;

pub use cosmos_sdk_query::Source;

/// Replay needs the ordered signing keys and voting powers, without
/// proposer priorities or transaction and block event logs.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(crate) enum Reads {
    Full,
    Replay,
}

/// Space logical requests to a rate-limited archive. Use the same wrapper
/// for the follower and the state queries so they share a single interval.
/// This synchronous adapter preserves the source's results and retry policy.
#[derive(Debug)]
pub struct Paced<S> {
    inner: S,
    interval: Duration,
    last_start: Mutex<Option<Instant>>,
}

impl<S> Paced<S> {
    /// Allow the first request immediately. A zero interval disables pacing.
    pub fn new(inner: S, interval: Duration) -> Self {
        Self {
            inner,
            interval,
            last_start: Mutex::new(None),
        }
    }

    fn wait(&self) -> Result<()> {
        if self.interval.is_zero() {
            return Ok(());
        }
        // Serialize admission only. Release the lock before network I/O.
        let mut last = self
            .last_start
            .lock()
            .map_err(|_| anyhow!("RPC pacing lock poisoned"))?;
        if let Some(previous) = *last {
            let remaining = self.interval.saturating_sub(previous.elapsed());
            if !remaining.is_zero() {
                std::thread::sleep(remaining);
            }
        }
        *last = Some(Instant::now());
        Ok(())
    }
}

impl<S: Source> Source for Paced<S> {
    fn get(&self, path: &str) -> Result<Value> {
        self.wait()?;
        self.inner.get(path)
    }
}

/// A `CometBFT` RPC server.
#[derive(Debug)]
pub struct Rpc(light::RpcClient);

impl Rpc {
    /// A client of the server at `url`.
    #[must_use]
    pub fn new(url: &str, timeout: Duration) -> Self {
        Self(light::RpcClient::new(url, timeout))
    }
}

impl Source for Rpc {
    fn get(&self, path: &str) -> Result<Value> {
        self.0
            .get_json(path)
            .map_err(|e| anyhow!("GET {path}: {e:?}"))
    }
}

/// An integer that `CometBFT` encodes as a JSON string or number (absent: 0).
fn int(v: &Value) -> Result<i64> {
    match v {
        Value::Null => Ok(0),
        Value::String(s) => s.parse().with_context(|| format!("integer {s:?}")),
        _ => v.as_i64().with_context(|| format!("integer {v}")),
    }
}

/// Base64 bytes (absent or null: empty).
fn bytes(v: &Value) -> Result<Vec<u8>> {
    match v {
        Value::Null => Ok(Vec::new()),
        Value::String(s) => Ok(go_compat_base64::STD
            .decode(s.as_bytes())
            .map_err(|failure| failure.error)?),
        _ => bail!("expected base64, got {v}"),
    }
}

/// The server's latest height.
///
/// # Errors
/// Returns an error on an RPC failure or invalid response data.
pub fn latest_height(source: &dyn Source) -> Result<i64> {
    int(&source.get("/status")?["sync_info"]["latest_block_height"])
}

/// Read a signed header and all validator pages at the requested height.
/// The caller verifies the signatures and the validator set commitment.
///
/// # Errors
/// Returns an error on an RPC failure or invalid response data.
pub fn light_block(source: &dyn Source, height: i64) -> Result<LightBlock> {
    load_light_block(source, height, Reads::Full, None)
}

/// Read a signed header at the requested height, without fetching the
/// validator set. Callers must verify the signatures against their own set.
///
/// # Errors
/// Rejects an RPC or decoding failure, or a header or commit for a
/// different height.
pub fn signed_header(source: &dyn Source, height: i64) -> Result<SignedHeader> {
    let signed = &source.get(&format!("/commit?height={height}"))?["signed_header"];
    let header = header_from_json(&signed["header"]).map_err(|e| anyhow!("header: {e:?}"))?;
    if header.height != height {
        bail!("asked for header {height}, got {}", header.height);
    }
    let commit = commit_from_json(&signed["commit"]).map_err(|e| anyhow!("commit: {e:?}"))?;
    ensure!(commit.height == height, "wrong commit height");
    Ok(SignedHeader {
        header: Some(header),
        commit: Some(commit),
    })
}

pub(crate) fn load_light_block(
    source: &dyn Source,
    height: i64,
    reads: Reads,
    unchanged: Option<&ValidatorSet>,
) -> Result<LightBlock> {
    let signed = signed_header(source, height)?;
    let validator_set = match unchanged {
        Some(previous) => previous.clone(),
        None => validators_at(source, height, reads)?,
    };
    Ok(LightBlock {
        signed_header: Some(signed),
        validator_set: Some(validator_set),
    })
}

// Require the requested height and a stable, complete set of pages before
// building the set. The follower still verifies its hash and the commit.
fn validators_at(source: &dyn Source, height: i64, reads: Reads) -> Result<ValidatorSet> {
    let mut validators = Vec::new();
    let mut expected = None;
    for page in 1..=VALIDATOR_PAGES_MAX {
        let answer = source.get(&format!(
            "/validators?height={height}&page={page}&per_page={VALIDATORS_PER_PAGE}"
        ))?;
        ensure!(
            int(&answer["block_height"])? == height,
            "wrong validator height on page {page}"
        );
        let total = usize::try_from(int(&answer["total"])?)?;
        ensure!(
            (1..=VALIDATORS_PER_PAGE * VALIDATOR_PAGES_MAX).contains(&total),
            "invalid validator total {total}"
        );
        ensure!(
            *expected.get_or_insert(total) == total,
            "validator total changed on page {page}"
        );
        let list = answer["validators"].as_array().context("validators")?;
        let count = usize::try_from(int(&answer["count"])?)?;
        // Servers may impose a smaller page size. Require forward
        // progress without accepting more than we asked for.
        let remaining = total
            .checked_sub(validators.len())
            .context("too many validators")?;
        ensure!(
            count == list.len() && (1..=remaining.min(VALIDATORS_PER_PAGE)).contains(&count),
            "wrong validator count on page {page}"
        );
        for v in list {
            let mut validator = validator_from_json(v).map_err(|e| anyhow!("validator: {e:?}"))?;
            if reads == Reads::Replay {
                // Priorities can change every block, independently of the set hash.
                validator.proposer_priority = 0;
            }
            validators.push(validator);
        }
        if validators.len() == total {
            return ValidatorSet::from_existing_validators(validators)
                .map_err(|e| anyhow!("validator set: {e}"));
        }
    }
    bail!("incomplete validator set")
}

/// The block at `height` and the ID the server reports for it.
///
/// # Errors
/// Returns an error on an RPC failure or invalid response data.
pub fn block(source: &dyn Source, height: i64) -> Result<(BlockId, Block)> {
    let answer = source.get(&format!("/block?height={height}"))?;
    let mut block = block_from_json(&answer["block"]).map_err(|e| anyhow!("block: {e:?}"))?;
    ensure!(block.header.height == height, "wrong block height");
    // celestia-core carries a data root in `Data.hash` and encodes it.
    // `CometBFT` has no such field: unset, the hash is the transactions' root.
    block.data.hash = None;
    let id = &answer["block_id"];
    let parts = &id["parts"];
    let id = BlockId {
        hash: hex::decode(id["hash"].as_str().context("block_id.hash")?)?,
        part_set_header: ctypes::PartSetHeader {
            total: u32::try_from(int(&parts["total"])?)?,
            hash: hex::decode(parts["hash"].as_str().context("block_id.parts.hash")?)?,
        },
    };
    Ok((id, block))
}

/// The consensus-relevant fields of each transaction result at `height`, and
/// its events. No header commits to the events.
///
/// # Errors
/// Returns an error on an RPC failure or invalid response data.
pub fn tx_results(source: &dyn Source, height: i64) -> Result<Vec<ExecTxResult>> {
    let answer = results_at(source, height)?;
    transactions(&answer, Reads::Full)
}

fn results_at(source: &dyn Source, height: i64) -> Result<Value> {
    let answer = source.get(&format!("/block_results?height={height}"))?;
    if int(&answer["height"])? != height {
        bail!("wrong block results height, expected {height}");
    }
    Ok(answer)
}

fn transactions(answer: &Value, reads: Reads) -> Result<Vec<ExecTxResult>> {
    let list = match &answer["txs_results"] {
        Value::Null => return Ok(Vec::new()),
        Value::Array(list) => list,
        _ => bail!("expected a list of transaction results"),
    };
    list.iter()
        .map(|r| {
            Ok(ExecTxResult {
                code: u32::try_from(int(&r["code"])?)?,
                data: bytes(&r["data"])?,
                gas_wanted: int(&r["gas_wanted"])?,
                gas_used: int(&r["gas_used"])?,
                events: match reads {
                    Reads::Full => events(&r["events"]),
                    Reads::Replay => Vec::new(),
                },
                ..ExecTxResult::default()
            })
        })
        .collect()
}

/// When requested, fetch both sets of diagnostics from the same response as the results
/// that will be checked against the next header.
pub(crate) fn block_results(
    source: &dyn Source,
    height: i64,
    reads: Reads,
) -> Result<(Vec<ExecTxResult>, Vec<Event>)> {
    let answer = results_at(source, height)?;
    Ok((
        transactions(&answer, reads)?,
        match reads {
            Reads::Full => events(&answer["finalize_block_events"]),
            Reads::Replay => Vec::new(),
        },
    ))
}

/// The events of the block at `height` itself, not of its transactions. No
/// header commits to them.
///
/// # Errors
/// Returns an error on an RPC failure or invalid response data.
pub fn block_events(source: &dyn Source, height: i64) -> Result<Vec<Event>> {
    let answer = results_at(source, height)?;
    Ok(events(&answer["finalize_block_events"]))
}

fn events(list: &Value) -> Vec<Event> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let attribute = |a: &Value| EventAttribute {
        key: text(&a["key"]),
        value: text(&a["value"]),
        index: a["index"].as_bool().unwrap_or_default(),
    };
    list.as_array()
        .into_iter()
        .flatten()
        .map(|event| Event {
            r#type: text(&event["type"]),
            attributes: event["attributes"]
                .as_array()
                .map(|list| list.iter().map(attribute).collect())
                .unwrap_or_default(),
        })
        .collect()
}

/// The consensus params in force at `height`.
///
/// # Errors
/// Returns an error on an RPC failure or invalid response data.
pub fn consensus_params(source: &dyn Source, height: i64) -> Result<ConsensusParams> {
    let answer = source.get(&format!("/consensus_params?height={height}"))?;
    ensure!(
        int(&answer["block_height"])? == height,
        "wrong consensus params height"
    );
    consensus_params_from_json(&answer["consensus_params"])
        .map_err(|e| anyhow!("consensus params: {e:?}"))
}
