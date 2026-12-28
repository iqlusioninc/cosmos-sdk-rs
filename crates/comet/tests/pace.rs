//! A single RPC interval covers header and state queries, including errors.
use anyhow::{Context as _, Result, bail};
use cosmos_sdk_comet::source::{Paced, Source};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[test]
fn a_failed_request_consumes_its_slot_without_being_retried() -> Result<()> {
    let paths = Mutex::new(Vec::new());
    let source = |path: &str| -> Result<Value> {
        paths
            .lock()
            .map_err(|_| anyhow::anyhow!("path lock"))?
            .push(path.to_owned());
        if path == "/commit" {
            bail!("unavailable");
        }
        Ok(json!({"result":path}))
    };
    let interval = Duration::from_millis(12);
    let paced = Paced::new(source, interval);
    let start = Instant::now();
    assert_eq!(
        paced
            .get("/commit")
            .err()
            .context("expected an error")?
            .to_string(),
        "unavailable"
    );
    assert_eq!(paced.get("/abci_query")?, json!({"result":"/abci_query"}));
    assert!(start.elapsed() >= interval);
    assert_eq!(paced.get("/block")?, json!({"result":"/block"}));
    assert!(start.elapsed() >= interval * 2);
    assert_eq!(
        *paths.lock().map_err(|_| anyhow::anyhow!("path lock"))?,
        ["/commit", "/abci_query", "/block"]
    );
    Ok(())
}

#[test]
fn disabling_spacing_preserves_the_source() -> Result<()> {
    let source = Paced::new(|path: &str| Ok(json!(path)), Duration::ZERO);
    assert_eq!(source.get("/commit?height=17")?, json!("/commit?height=17"));
    Ok(())
}
