//! Query checks using the Hub and Osmosis proof fixtures.

use std::cell::Cell;

use anyhow::{Context as _, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use cosmos_sdk_query::{absence_proof, get};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Read {
    store: String,
    height: i64,
    app_hash: String,
    key: String,
    value: Option<String>,
    ops: Vec<Op>,
}

#[derive(Deserialize)]
struct Op {
    kind: String,
    key: String,
    data: String,
}

fn reads() -> Result<Vec<Read>> {
    Ok(serde_json::from_str(include_str!(
        "../../proofs/tests/fixtures/reads.json"
    ))?)
}

fn encode(hex: &str) -> Result<String> {
    Ok(STANDARD.encode(hex::decode(hex)?))
}

impl Read {
    fn reply(&self) -> Result<Value> {
        let mut ops = Vec::new();
        for op in &self.ops {
            ops.push(json!({
                "type": op.kind, "key":encode(&op.key)?, "data":encode(&op.data)?,
            }));
        }
        Ok(json!({"response": {
            "code":0, "height":self.height.to_string(), "key":encode(&self.key)?,
            "proofOps":{"ops":ops}, "value": self.value.as_deref().map(encode).transpose()?,
        }}))
    }

    fn check(&self, reply: &Value) -> Result<Option<Vec<u8>>> {
        let calls = Cell::new(0);
        let source = |path: &str| {
            calls.set(calls.get() + 1);
            let expected = format!(
                "/abci_query?path=%22/store/{}/key%22&data=0x{}&height={}&prove=true",
                self.store, self.key, self.height
            );
            ensure!(path == expected, "unexpected request");
            Ok(reply.clone())
        };
        let answer = get(
            &source,
            &self.store,
            &hex::decode(&self.key)?,
            self.height,
            &hex::decode(&self.app_hash)?,
        )?;
        assert_eq!(calls.get(), 1);
        Ok(answer)
    }
}

#[test]
fn hub_and_osmosis_values_and_gaps() -> Result<()> {
    for read in reads()? {
        let mut reply = read.reply()?;
        let expected = read.value.as_deref().map(hex::decode).transpose()?;
        assert_eq!(read.check(&reply)?, expected);
        reply["response"]["height"] = read.height.into();
        assert_eq!(read.check(&reply)?, expected);
        let key = hex::decode(&read.key)?;
        let root = hex::decode(&read.app_hash)?;
        let gap = absence_proof(
            &|_: &str| Ok(reply.clone()),
            &read.store,
            &key,
            read.height,
            &root,
        );
        if expected.is_some() {
            assert!(gap.is_err());
        } else {
            assert_eq!(gap?.key(), key);
        }
        reply["response"]["value"] = "".into();
        assert_eq!(read.check(&reply).is_ok(), expected.is_none());
        reply["response"]["value"] = "YQ==".into();
        assert!(read.check(&reply).is_err());
    }
    Ok(())
}

#[test]
fn binds_response_to_height_key_store_and_root() -> Result<()> {
    let mut read = reads()?.into_iter().next().context("fixture missing")?;
    let reply = read.reply()?;
    for (pointer, bad) in [
        ("/response/code", 1.into()),
        ("/response/key", Value::Null),
        ("/response/height", (read.height - 1).into()),
        ("/response/proofOps/ops", json!([])),
        ("/response/proofOps/ops/0/key", "AA==".into()),
        ("/response/proofOps/ops/0/type", "ics23:simple".into()),
        ("/response/proofOps/ops/1/key", "AA==".into()),
        ("/response/proofOps/ops/1/data", "malformed".into()),
    ] {
        let mut changed = reply.clone();
        *changed.pointer_mut(pointer).context("missing field")? = bad;
        assert!(read.check(&changed).is_err(), "{pointer}");
    }
    read.app_hash = "00".repeat(32);
    assert!(read.check(&reply).is_err());
    Ok(())
}

#[test]
fn rejects_invalid_paths_before_sending() {
    let called = Cell::new(false);
    let source = |_: &str| {
        called.set(true);
        Ok(Value::Null)
    };
    for name in ["", "..", "a/b", "bank?height=0", "acc%22"] {
        assert!(get(&source, name, &[1], 3, &[0; 32]).is_err());
    }
    assert!(get(&source, "bank", &[1], 0, &[0; 32]).is_err());
    assert!(!called.get());
}

#[test]
fn one_store_proof_cannot_establish_the_whole_inventory() -> Result<()> {
    use cosmos_sdk_query::{store_root, store_roots};
    let source = |path: &str| {
        ensure!(
            path == "/abci_query?path=%22/store/bank/key%22&data=0x00&height=34498702&prove=true",
            "unexpected path"
        );
        Ok(serde_json::from_str(include_str!(
            "fixtures/cosmoshub-34498702-bank.json"
        ))?)
    };
    // App hash in the recorded header at 34,498,703.
    let hash = hex::decode("A9F84E8A77C5C099C747CDA0FC000CDBD9CC63B44EE7E6BC529F435F748A8B47")?;
    store_root(&source, "bank", 34_498_702, &hash)?;
    assert!(store_root(&source, "bank", 34_498_702, &[0; 32]).is_err());
    assert!(store_roots(&source, &["bank"], 34_498_702, &hash).is_err());
    assert!(store_roots(&source, &["bank", "bank"], 34_498_702, &hash).is_err());
    Ok(())
}

#[test]
fn go_base64_decoding_preserves_the_checked_proof() -> Result<()> {
    for read in reads()? {
        let mut reply = read.reply()?;
        let expected = read.check(&reply)?;
        let key = &mut reply["response"]["key"];
        *key = format!("\r\n{}\r", key.as_str().context("missing key")?).into();
        let data = &mut reply["response"]["proofOps"]["ops"][0]["data"];
        let mut lines = data.as_str().context("missing proof")?.to_owned();
        lines.insert(1, '\n');
        *data = lines.into();
        assert_eq!(read.check(&reply)?, expected);

        reply["response"]["proofOps"]["ops"][0]["data"] = "Zg=\n!".into();
        let error = read.check(&reply).err().context("bad padding accepted")?;
        assert_eq!(error.to_string(), "illegal base64 data at input byte 3");
        reply["response"]["proofOps"]["ops"][0]["data"] = Value::Null;
        assert!(read.check(&reply).is_err());
    }
    Ok(())
}
