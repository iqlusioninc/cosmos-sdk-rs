//! An SDK dump with two stores, including one empty store.
use std::{fs, io::Write as _, path::Path};

use anyhow::Result;
use cosmos_sdk_restore::DESCRIPTOR_FILE;
use cosmos_sdk_snapshots::wire::proto::{Metadata, Snapshot};
use flate2::{Compression, write::ZlibEncoder};
use multistore::{CommitId, Store, StoreKind};
use prost::Message as _;
use sha2::{Digest as _, Sha256};

pub(super) const STORES: &[&str] = &["bank", "params"];

pub(super) fn dump(path: &Path) -> Result<CommitId> {
    let mut store = Store::new();
    for name in STORES {
        store.mount_store(*name, StoreKind::Iavl)?;
    }
    for key in 0u8..=20 {
        store
            .get_store_mut("bank")?
            .tree_mut()
            .set(vec![key], vec![key + 1])?;
    }
    let commit = store.commit()?;
    let mut items = Vec::new();
    cosmos_sdk_restore::export::write_items(&store, 1, &mut items)?;
    let mut output = ZlibEncoder::new(Vec::new(), Compression::new(7));
    output.write_all(&items)?;
    let compressed = output.finish()?;
    fs::create_dir(path)?;
    let mut chunk_hashes = Vec::new();
    for (index, chunk) in compressed.chunks(32).enumerate() {
        fs::write(path.join(index.to_string()), chunk)?;
        chunk_hashes.push(Sha256::digest(chunk).to_vec());
    }
    assert!(chunk_hashes.len() > 1);
    let descriptor = Snapshot {
        height: 1,
        format: 3,
        chunks: u32::try_from(chunk_hashes.len())?,
        hash: Sha256::digest(&compressed).to_vec(),
        metadata: Some(Metadata { chunk_hashes }),
    };
    fs::write(path.join(DESCRIPTOR_FILE), descriptor.encode_to_vec())?;
    Ok(commit)
}
