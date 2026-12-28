//! Cross-profile export with distinct code stores and duplicate contract IDs.

use std::fs;
use std::sync::atomic::AtomicBool;

use anyhow::Result;
use cosmos_sdk_restore::{export::Source, open_with_options, restore_for_sdk};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use multistore::{Store, StoreKind, StoreOptions};
use sha2::{Digest as _, Sha256};

const STORES: &[&str] = &["bank", "08-wasm", "wasm", "params"];
const OSMOSIS: SdkVersion = SdkVersion::OsmosisV0_50_14V30;
const CONTRACT: &[u8] = b"contract";
const CLIENT: &[u8] = b"light client";

fn source() -> Result<Store> {
    let mut store = Store::new();
    for name in STORES {
        store.mount_store(*name, StoreKind::Iavl)?;
    }
    let clients = store.get_store_mut("08-wasm")?.tree_mut();
    clients.set([&[0][..], &Sha256::digest(CLIENT)].concat(), vec![])?;
    let contracts = store.get_store_mut("wasm")?.tree_mut();
    let info = [&[0x0a, 32][..], &Sha256::digest(CONTRACT)].concat();
    for id in [1_u64, 2] {
        contracts.set([&[1][..], &id.to_be_bytes()].concat(), info.clone())?;
    }
    store.commit()?;
    Ok(store)
}

fn code_path(state: &std::path::Path, name: &str, code: &[u8]) -> std::path::PathBuf {
    state.join(name).join(format!("{:x}", Sha256::digest(code)))
}

#[test]
fn pinned_view_round_trips_on_both_chains() -> Result<()> {
    let temporary = tempfile::tempdir()?;
    let state = temporary.path();
    for (name, bytes) in [("08-wasm", CLIENT), ("wasm", CONTRACT)] {
        fs::create_dir(state.join(name))?;
        fs::write(code_path(state, name, bytes), bytes)?;
    }

    let mut store = source()?;
    let original = store.last_commit_id()?;
    let view = Source::new(SdkVersion::UpstreamV0_53_9, &store)?;
    store
        .get_store_mut("bank")?
        .tree_mut()
        .set(vec![1], vec![9])?;
    assert_eq!(store.commit()?.version, 2);
    assert_eq!(view.height(), 1);
    let cancel = AtomicBool::new(false);
    let dump = state.join("out");
    let descriptor = view.write(state, &dump, &cancel)?;
    assert_eq!(descriptor.height, 1);
    assert_eq!(descriptor.chunks, 1);
    assert!(view.write(state, &dump, &cancel).is_err());

    let destination = state.join("imported");
    let options = StoreOptions::default();
    let restored = restore_for_sdk(
        OSMOSIS,
        &dump,
        1,
        &original.hash,
        STORES,
        &destination,
        options,
    )?;
    assert_eq!(restored.commit, original);
    assert_eq!(restored.codes["wasm"].len(), 1);
    assert_eq!(restored.codes["08-wasm"].len(), 1);
    let imported = open_with_options(&destination, STORES, options)?;
    let copy =
        Source::new(OSMOSIS, &imported)?.write(&destination, &state.join("copy"), &cancel)?;
    assert_eq!(descriptor, copy);
    Ok(())
}

#[test]
fn failed_writes_leave_no_partial_or_replacement_dump() -> Result<()> {
    let temporary = tempfile::tempdir()?;
    let state = temporary.path();
    let store = source()?;
    assert!(Source::new(SdkVersion::Celestia(CelestiaSdk::V0_46), &store).is_err());
    let view = Source::new(OSMOSIS, &store)?;
    let dest = state.join("output");
    assert!(view.write(state, &dest, &AtomicBool::new(true)).is_err());
    assert!(view.write(state, &dest, &AtomicBool::new(false)).is_err());
    assert_eq!(fs::read_dir(state)?.count(), 0);
    fs::create_dir(state.join("08-wasm"))?;
    fs::write(code_path(state, "08-wasm", CLIENT), b"changed")?;
    assert!(view.write(state, &dest, &AtomicBool::new(false)).is_err());
    assert!(!dest.exists());

    // A different writer has acquired the destination while staging.
    let race = cosmos_sdk_snapshots::write_dump(&dest, |dir| {
        fs::write(dir.join("ours"), b"unpublished")?;
        fs::create_dir(&dest)?;
        Ok(())
    });
    assert!(race.is_err());
    assert_eq!(fs::read_dir(&dest)?.count(), 0);
    assert_eq!(fs::read_dir(state)?.count(), 2);
    Ok(())
}
