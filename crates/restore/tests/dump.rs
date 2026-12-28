//! An SDK dump with two stores, including one empty store.
use std::{fs, io::Write as _, path::Path};

use anyhow::Result;
use cosmos_sdk_restore::{DESCRIPTOR_FILE, open_with_options, restore_for_sdk};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use flate2::{Compression, write::ZlibEncoder};
use multistore::{CommitId, Store, StoreKind, StoreOptions};
use prost::Message as _;
use sha2::{Digest as _, Sha256};
use snapshots::proto::{Metadata, Snapshot};

const STORES: &[&str] = &["bank", "params"];

fn dump(path: &Path) -> Result<CommitId> {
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
    snapshots::write_items(&store, 1, &mut items)?;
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

#[test]
fn two_profiles_reopen_the_committed_database() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let source = temp.path().join("dump");
    let commit = dump(&source)?;
    let options = StoreOptions {
        node_cache_size: 512,
        ..StoreOptions::default()
    };
    for (label, sdk) in [
        ("hub", SdkVersion::UpstreamV0_53_9),
        ("osmosis", SdkVersion::OsmosisV0_50_14V30),
    ] {
        let destination = temp.path().join(label);
        let result = restore_for_sdk(sdk, &source, 1, &commit.hash, STORES, &destination, options)?;
        assert_eq!(result.commit, commit);
        assert_eq!(result.nodes["bank"], 41);
        assert_eq!(result.nodes["params"], 0);
        let reopened = open_with_options(&destination, STORES, options)?;
        assert_eq!(reopened.last_commit_id()?, commit);
        assert_eq!(reopened.working_hash()?, commit.hash);
        assert_eq!(reopened.get_store("bank")?.get(&[18])?, Some(vec![19]));
    }
    Ok(())
}

#[test]
fn inconsistent_snapshots_are_never_published() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let source = temp.path().join("dump");
    let commit = dump(&source)?;
    let destination = temp.path().join("state");
    let options = StoreOptions::default();
    let check = |sdk, names: &[&str], hash: &[u8]| {
        assert!(restore_for_sdk(sdk, &source, 1, hash, names, &destination, options).is_err());
        assert!(!destination.exists());
    };
    let sdk = SdkVersion::OsmosisV0_50_14V30;
    check(sdk, STORES, &[0; 32]);
    check(sdk, &["bank"], &commit.hash);
    check(
        SdkVersion::Celestia(CelestiaSdk::V0_46),
        STORES,
        &commit.hash,
    );
    fs::write(source.join("1"), [1, 2, 3])?;
    check(sdk, STORES, &commit.hash);
    assert_eq!(fs::read_dir(temp.path())?.count(), 1);
    Ok(())
}
