//! Verified Cosmos SDK queries over a caller-provided `CometBFT` JSON-RPC source.
//!
//! The application authenticates the app hash in the next header and
//! chooses the store names. A remote server or an offline recording can
//! supply the answers. No network transport or chain registry is required.

use anyhow::{Context as _, Result, anyhow, ensure};
use cosmos_sdk_proofs::commit::{CommitId, StoreInfo, commit_info_hash};
use cosmos_sdk_proofs::{CommitmentOp, Hash, ProofOp, StoreProof};
use serde_json::Value;

/// Answers GET requests on a `CometBFT` RPC server.
pub trait Source {
    /// The JSON-RPC result for a relative request path.
    ///
    /// # Errors
    /// Returns an error for a missing recording or failed request.
    fn get(&self, path: &str) -> Result<Value>;
}

impl<F> Source for F
where
    F: Fn(&str) -> Result<Value>,
{
    fn get(&self, path: &str) -> Result<Value> {
        self(path)
    }
}

fn bytes(value: &Value) -> Result<Vec<u8>> {
    let encoded = value.as_str().context("expected base64 bytes")?;
    Ok(go_compat_base64::STD
        .decode(encoded.as_bytes())
        .map_err(|failure| failure.error)?)
}

fn height_matches(field: &Value, height: i64) -> bool {
    match field {
        Value::String(text) => text.parse() == Ok(height),
        _ => field.as_i64() == Some(height),
    }
}

/// A store's candidate value and the two proof operations.
struct Answer {
    value: Option<Vec<u8>>,
    proof: StoreProof,
}

fn query(source: &dyn Source, store: &str, key: &[u8], height: i64) -> Result<Answer> {
    ensure!(height > 0, "state height must be positive");
    // This segment is used inside a quoted URL path. Reject separators
    // and query parameters before handing it to the transport.
    ensure!(
        !store.is_empty()
            && !matches!(store, "." | "..")
            && store
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_-.".contains(&byte)),
        "invalid store name"
    );
    let answer = source.get(&format!(
        "/abci_query?path=%22/store/{store}/key%22&data=0x{}&height={height}&prove=true",
        hex::encode(key)
    ))?;
    let response = &answer["response"];
    ensure!(
        response["code"] == 0,
        "ABCI query failed for {store} at {height}"
    );
    ensure!(
        height_matches(&response["height"], height),
        "wrong ABCI response height"
    );
    ensure!(bytes(&response["key"])? == key, "wrong ABCI response key");
    let ops = response["proofOps"]["ops"]
        .as_array()
        .with_context(|| format!("no proof from store {store} at {height}"))?;
    let op = |i: usize| -> Result<ProofOp> {
        let op = ops.get(i).context("missing proof op")?;
        Ok(ProofOp {
            field_type: op["type"].as_str().context("proof op type")?.to_owned(),
            key: bytes(&op["key"])?,
            data: bytes(&op["data"])?,
        })
    };
    ensure!(ops.len() == 2, "expected 2 proof ops, got {}", ops.len());
    let proof = StoreProof::from_ops([op(0)?, op(1)?], store.as_bytes(), key)?;
    let value = match &response["value"] {
        Value::Null => Vec::new(),
        encoded => bytes(encoded)?,
    };
    // Comet may encode a missing value as null or empty bytes. An empty
    // answer can only be accepted with a proof of non-membership.
    Ok(Answer {
        value: (!value.is_empty()).then_some(value),
        proof,
    })
}

/// The value of `key` in `store` after block `height`, proven against
/// `app_hash` (from header `height + 1`). `None` when the key is proven
/// absent. Empty bytes also require a proof of absence.
///
/// # Errors
/// Returns an error when the source fails or its response or proof
/// disagrees with the requested height, store, key or app hash.
pub fn get(
    source: &dyn Source,
    store: &str,
    key: &[u8],
    height: i64,
    app_hash: &[u8],
) -> Result<Option<Vec<u8>>> {
    let answer = query(source, store, key, height)?;
    answer.proof.verify(app_hash, answer.value.as_deref())?;
    Ok(answer.value)
}

/// Return the IAVL operation that proves this exact key absent at this root.
/// Ordered readers can use its adjacent leaves without capturing the RPC
/// response themselves or requesting a second, unchecked proof.
///
/// # Errors
/// Returns an error for an empty key, an included value or a failed read.
pub fn absence_proof(
    source: &dyn Source,
    store: &str,
    key: &[u8],
    height: i64,
    app_hash: &[u8],
) -> Result<CommitmentOp> {
    ensure!(!key.is_empty(), "expected a nonempty key");
    let answer = query(source, store, key, height)?;
    ensure!(answer.value.is_none(), "expected an absent key");
    Ok(answer.proof.verify(app_hash, None)?)
}

/// Check a single IAVL root for diagnostics. This verifies the outer
/// commitment only and makes no statement about a particular key.
///
/// # Errors
/// Returns an error on a failed query or an unverified store root.
pub fn store_root(source: &dyn Source, store: &str, height: i64, app_hash: &[u8]) -> Result<Hash> {
    let proof = query(source, store, &[0], height)?.proof;
    Ok(proof.store_root(app_hash)?)
}

/// The root of each of `stores` after block `height`, each proven against
/// `app_hash`. Also rebuilds the app hash from the roots, so the call fails
/// if the chain has any other committed store. Use this for applications
/// whose commitment contains only IAVL stores. The returned roots retain
/// the caller's ordering.
///
/// # Errors
/// Returns an error for an invalid inventory, failed request or
/// unauthenticated root.
pub fn store_roots(
    source: &dyn Source,
    stores: &[&str],
    height: i64,
    app_hash: &[u8],
) -> Result<Vec<StoreInfo>> {
    let mut infos = Vec::with_capacity(stores.len());
    for store in stores {
        let hash = store_root(source, store, height, app_hash)?;
        infos.push(StoreInfo {
            name: (*store).to_owned(),
            commit_id: Some(CommitId {
                version: height,
                hash,
            }),
        });
    }
    let rebuilt = commit_info_hash(&infos).map_err(|e| anyhow!("app hash: {e}"))?;
    ensure!(
        rebuilt == app_hash,
        "the app hash rebuilt from {} stores is {}, expected {}",
        stores.len(),
        hex::encode_upper(rebuilt),
        hex::encode_upper(app_hash)
    );
    Ok(infos)
}
