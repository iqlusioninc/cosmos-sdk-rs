//! Export committed IAVL views and restore format-3 SDK dumps.
//!
//! Each application supplies its SDK release, store list, trusted root
//! and storage options. The database is reopened and checked before it
//! becomes visible at the requested destination.

mod archive;
pub mod export;
pub mod sync;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context as _, Result, anyhow, bail};
use cosmos_sdk_snapshots::wire::proto::snapshot_item::Item;
use cosmos_sdk_snapshots::{CODE_EXTENSIONS, DECODED_BYTES_MAX, Stage, code_range};
pub use cosmos_sdk_snapshots::{read_code, read_code_with_limit};
use cosmos_sdk_version::SdkVersion;
use kvdb::{DbOptions, KvBackend};
use multistore::{CommitId, Store, StoreKind, StoreOptions};

pub use cosmos_sdk_snapshots::wire::DUMP_DESCRIPTOR_FILE as DESCRIPTOR_FILE;

/// Name of the state database.
const DATABASE: &str = "application";

/// State and code inventory after publication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// Height and app hash of the state.
    pub commit: CommitId,
    /// IAVL nodes imported into each store.
    pub nodes: BTreeMap<String, u64>,
    /// Code hashes imported for each extension.
    pub codes: BTreeMap<String, BTreeSet<[u8; 32]>>,
}

/// Adapt the format-3 SDK dump reader and IAVL database to a chain's
/// SDK release. The caller supplies its own trusted root and store list.
/// Accept a dump directory or a gzip-compressed tar archive written by
/// the SDK. Archive chunks are staged privately until the import ends.
///
/// # Errors
/// Rejects inconsistent descriptors, chunks, stores, nodes, code and
/// commitments. An unsupported format or filesystem error stops import.
pub fn restore_for_sdk(
    sdk: SdkVersion,
    snapshot: &Path,
    height: i64,
    app_hash: &[u8],
    stores: &[&str],
    destination: &Path,
    options: StoreOptions,
) -> Result<Restored> {
    let mut stage = Stage::new(
        sdk,
        cosmos_sdk_snapshots::wire::CURRENT_FORMAT,
        height,
        app_hash,
        stores,
        destination,
    )?;
    let commit = {
        let expected = u64::try_from(height)?;
        let incoming = if snapshot.symlink_metadata()?.is_file() {
            Some(archive::receive(sdk, snapshot, expected, stage.path())?)
        } else {
            None
        };
        let dir = incoming.as_ref().map_or(snapshot, sync::Incoming::path);
        let mut items =
            cosmos_sdk_snapshots::wire::SnapshotItems::open_dump(dir, expected, DECODED_BYTES_MAX)?;
        let mut store = mount(stage.path(), stores, options)?;
        let mut restorer = store.restore(height)?;
        while let Some(item) = items.next_item()? {
            match item {
                Item::Store(s) => {
                    stage.start_store(&s.name)?;
                    restorer.start_store(&s.name)?;
                }
                Item::Iavl(node) => {
                    stage.count_node()?;
                    restorer.add_node(iavl::ExportNode {
                        key: node.key,
                        value: node.value,
                        version: node.version,
                        height: i8::try_from(node.height).context("node height")?,
                    })?;
                }
                Item::Extension(e) => stage.start_extension(&e.name, e.format)?,
                Item::ExtensionPayload(p) => stage.add_payload(&p.payload)?,
            }
        }
        if let Some(incoming) = incoming {
            incoming.discard()?;
        }
        restorer.finish()?
    };
    let mut verified = stage.finish(commit.version, &commit.hash)?;
    // Compare the code references and both roots on an independent reopen.
    // Close all database handles before the SDK publishes the directory.
    let (persisted, working) = {
        let reopened = open_with_options(verified.path(), stores, options)?;
        for name in CODE_EXTENSIONS {
            if reopened.has_store(name) {
                let (lower, upper) = code_range(name)?;
                let tree = reopened.get_store(name)?.tree();
                let entries = tree.iter(Some(&lower), Some(&upper)).map(|entry| {
                    let entry = entry?;
                    Ok((entry.key, entry.value))
                });
                verified.check_code(name, entries)?;
            }
        }
        (reopened.last_commit_id()?, reopened.working_hash()?)
    };
    let inventory = verified.publish(persisted.version, &persisted.hash, &working)?;
    Ok(Restored {
        commit,
        nodes: inventory.nodes,
        codes: inventory.codes,
    })
}

/// Opens the database of the state in `dir`, or creates it.
///
/// # Errors
/// Returns an error if the configured database backend cannot open the path.
pub fn open_database(dir: &Path) -> Result<Arc<dyn KvBackend>> {
    kvdb::open_backend(dir, DATABASE, &DbOptions::default())
        .map_err(|e| anyhow!("open database in {}: {e}", dir.display()))
}

fn mount(dir: &Path, stores: &[&str], options: StoreOptions) -> Result<Store> {
    let mut store = Store::open(open_database(dir)?, options);
    for name in stores {
        store.mount_store(*name, StoreKind::Iavl)?;
    }
    Ok(store)
}

/// Open the latest committed state using the application's store settings.
///
/// # Errors
/// Returns an error if the directory is absent, mounting fails or the
/// latest version cannot be loaded.
pub fn open_with_options(state: &Path, stores: &[&str], options: StoreOptions) -> Result<Store> {
    if !state.is_dir() {
        bail!("no state in {}", state.display());
    }
    let mut store = mount(state, stores, options)?;
    store.load_latest_version()?;
    Ok(store)
}
