//! The SDK coordinator uses a caller-supplied IAVL stream and authenticated roots.
use std::fs;
use std::io::Write as _;
use std::path::Path;

use anyhow::{Result, anyhow};
use cosmos_sdk_snapshots::{
    Stage, Verified, code_range, decode_gzip_extension, read_code, read_code_with_limit,
    read_snapshot_file,
};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest as _, Sha256};

const GAIA: SdkVersion = SdkVersion::UpstreamV0_53_9;
const OSMOSIS: SdkVersion = SdkVersion::OsmosisV0_50_14V30;
const ROOT: [u8; 32] = [32; 32];
const CODE: &[u8] = b"first code";
const CLIENT: &[u8] = b"second code";

fn gzip(input: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(input)?;
    Ok(encoder.finish()?)
}

fn entry(id: u64, code: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let key = [&[1][..], &id.to_be_bytes()].concat();
    let info = [&[10, 32][..], &Sha256::digest(code)[..], &[18, 1, 0]].concat();
    (key, info)
}

fn database(dest: &Path) -> Result<Verified> {
    let mut stage = Stage::new(OSMOSIS, 3, 11, &ROOT, &["bank"], dest)?;
    stage.start_store("bank")?;
    fs::write(stage.path().join("db"), b"marker")?;
    stage.finish(11, &ROOT)
}

#[test]
fn both_modules_use_their_own_authenticated_keyspace() -> Result<()> {
    assert_eq!(code_range("08-wasm")?, ([0], [1]));
    assert_eq!(code_range("wasm")?, ([1], [2]));
    assert!(code_range("other").is_err());
    let parent = tempfile::tempdir()?;
    let dest = parent.path().join("published");
    let mut stage = Stage::new(GAIA, 3, 11, &ROOT, &["08-wasm", "bank", "wasm"], &dest)?;
    stage.start_store("08-wasm")?;
    stage.count_node()?;
    stage.start_store("bank")?;
    stage.start_store("wasm")?;
    stage.count_node()?;
    stage.count_node()?;
    stage.start_extension("wasm", 1)?;
    stage.add_payload(&gzip(CODE)?)?;
    stage.start_extension("08-wasm", 1)?;
    stage.add_payload(&gzip(CLIENT)?)?;
    let mut verified = stage.finish(11, &ROOT)?;
    assert!(!dest.exists());
    verified.check_code("wasm", [Ok(entry(1, CODE)), Ok(entry(2, CODE))])?;
    let client_key = [&[0][..], &Sha256::digest(CLIENT)[..]].concat();
    verified.check_code("08-wasm", [Ok((client_key, vec![]))])?;
    let inventory = verified.publish(11, &ROOT, &ROOT)?;
    assert_eq!(inventory.nodes["bank"], 0);
    assert_eq!(inventory.nodes["08-wasm"], 1);
    assert_eq!(inventory.nodes["wasm"], 2);
    assert_eq!(inventory.codes["wasm"].len(), 1);
    let hash = Sha256::digest(CODE).into();
    assert_eq!(read_code(&dest, "wasm", &hash)?, CODE);
    assert_eq!(
        read_code(&dest, "08-wasm", &Sha256::digest(CLIENT).into())?,
        CLIENT
    );
    assert!(read_code(&dest, "../wasm", &hash).is_err());
    assert!(read_code_with_limit(&dest, "wasm", &hash, CODE.len() - 1).is_err());
    fs::write(dest.join("wasm").join(hex::encode(hash)), b"changed")?;
    assert!(read_code(&dest, "wasm", &hash).is_err());
    Ok(())
}

#[test]
fn store_boundaries_and_release_format_are_checked_before_publication() -> Result<()> {
    let parent = tempfile::tempdir()?;
    let dest = parent.path().join("state");
    let legacy = SdkVersion::Celestia(CelestiaSdk::V0_46);
    for (sdk, format) in [(legacy, 3), (GAIA, 2), (OSMOSIS, 2)] {
        assert!(Stage::new(sdk, format, 11, &ROOT, &["bank"], &dest).is_err());
    }
    let mut old = Stage::new(legacy, 2, 11, &ROOT, &["bank"], &dest)?;
    old.start_store("bank")?;
    assert!(old.start_extension("wasm", 1).is_err());
    drop(old);
    assert!(Stage::new(GAIA, 3, 11, &ROOT, &["bank", "bank"], &dest).is_err());
    let new = || Stage::new(GAIA, 3, 11, &ROOT, &["bank", "wasm"], &dest);
    let mut stage = new()?;
    assert!(stage.count_node().is_err());
    assert!(stage.start_store("missing").is_err());
    stage.start_store("bank")?;
    assert!(stage.start_store("bank").is_err());
    assert!(stage.start_extension("wasm", 1).is_err());
    assert!(stage.finish(11, &ROOT).is_err());
    let mut stage = new()?;
    stage.start_store("bank")?;
    stage.start_store("wasm")?;
    assert!(stage.add_payload(&[]).is_err());
    assert!(stage.start_extension("../wasm", 1).is_err());
    assert!(stage.start_extension("wasm", 2).is_err());
    stage.start_extension("wasm", 1)?;
    assert!(stage.start_store("wasm").is_err());
    assert!(stage.count_node().is_err());
    stage.add_payload(&gzip(CODE)?)?;
    assert!(stage.add_payload(&gzip(CODE)?).is_err());
    assert!(stage.start_extension("wasm", 1).is_err());
    assert!(stage.finish(11, &[0; 32]).is_err());
    assert_eq!(fs::read_dir(parent.path())?.count(), 0);
    Ok(())
}

#[test]
fn every_mounted_code_store_requires_a_complete_match() -> Result<()> {
    let parent = tempfile::tempdir()?;
    let dest = parent.path().join("state");
    let setup = |payload: bool| -> Result<Verified> {
        let mut stage = Stage::new(OSMOSIS, 3, 11, &ROOT, &["wasm"], &dest)?;
        stage.start_store("wasm")?;
        if payload {
            stage.start_extension("wasm", 1)?;
            stage.add_payload(&gzip(CODE)?)?;
        }
        stage.finish(11, &ROOT)
    };
    assert!(setup(false)?.publish(11, &ROOT, &ROOT).is_err());
    let mut absent = setup(false)?;
    assert!(absent.check_code("wasm", [Ok(entry(1, CODE))]).is_err());
    assert!(absent.publish(11, &ROOT, &ROOT).is_err());
    let mut verified = setup(true)?;
    assert!(verified.check_code("wasm", []).is_err());
    assert!(verified.check_code("wasm", [Ok(entry(1, CLIENT))]).is_err());
    assert!(
        verified
            .check_code("wasm", [Ok((vec![1], vec![10, 0]))])
            .is_err()
    );
    assert!(verified.check_code("wasm", [Ok((vec![], vec![]))]).is_err());
    assert!(
        verified
            .check_code("wasm", [Ok(entry(1, CODE)), Err(anyhow!("database error"))])
            .is_err()
    );
    assert!(verified.publish(11, &ROOT, &ROOT).is_err());
    assert_eq!(fs::read_dir(parent.path())?.count(), 0);
    Ok(())
}

#[test]
fn persisted_height_commit_and_working_hash_are_independent_gates() -> Result<()> {
    let parent = tempfile::tempdir()?;
    let dest = parent.path().join("state");
    assert!(database(&dest)?.publish(12, &ROOT, &ROOT).is_err());
    assert!(database(&dest)?.publish(11, &[0; 32], &ROOT).is_err());
    assert!(database(&dest)?.publish(11, &ROOT, &[0; 32]).is_err());
    assert_eq!(fs::read_dir(parent.path())?.count(), 0);
    let ready = database(&dest)?;
    fs::create_dir(&dest)?;
    assert!(ready.publish(11, &ROOT, &ROOT).is_err());
    assert_eq!(fs::read_dir(&dest)?.count(), 0);
    assert_eq!(fs::read_dir(parent.path())?.count(), 1);
    assert!(database(&dest).is_err());
    Ok(())
}

#[test]
fn files_and_gzip_members_are_bounded_and_nonempty() -> Result<()> {
    let member = gzip(CODE)?;
    assert_eq!(decode_gzip_extension(&member, CODE.len())?, CODE);
    assert!(decode_gzip_extension(&member, CODE.len() - 1).is_err());
    assert!(decode_gzip_extension(&gzip(&[])?, 1).is_err());
    assert!(decode_gzip_extension(&member[..member.len() - 1], 100).is_err());
    assert!(decode_gzip_extension(&[member.clone(), member].concat(), 100).is_err());
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("code");
    fs::write(&path, [])?;
    assert!(read_snapshot_file(&path, 100).is_err());
    fs::write(&path, CODE)?;
    assert_eq!(read_snapshot_file(&path, CODE.len())?, CODE);
    assert!(read_snapshot_file(&path, CODE.len() - 1).is_err());
    assert!(read_snapshot_file(dir.path(), 100).is_err());
    #[cfg(unix)]
    {
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(path, &link)?;
        assert!(read_snapshot_file(&link, 100).is_err());
    }
    Ok(())
}

#[test]
fn occupied_destination_takes_precedence_over_bad_inputs() -> Result<()> {
    let parent = tempfile::tempdir()?;
    let occupied = |path: &Path| -> Result<()> {
        // Gaia's restore command checks its destination even when the
        // trusted root is empty. Preserve the user-facing error.
        let error = Stage::new(GAIA, 3, 4, &[], &["bank"], path)
            .err()
            .ok_or_else(|| anyhow!("occupied output accepted"))?;
        assert!(error.to_string().contains("already exists"));
        Ok(())
    };
    occupied(parent.path())?;
    #[cfg(unix)]
    {
        let link = parent.path().join("dangling");
        std::os::unix::fs::symlink(parent.path().join("absent"), &link)?;
        occupied(&link)?;
        assert!(link.is_symlink());
    }
    Ok(())
}

#[test]
fn disk_and_peer_chunks_have_the_same_bounds_and_digest() -> Result<()> {
    use cosmos_sdk_snapshots::{CHUNK_SIZE, chunk_matches, read_chunk};
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("3");
    let digest = Sha256::digest(CODE);
    fs::write(&path, CODE)?;
    assert!(chunk_matches(CODE, &digest));
    assert_eq!(read_chunk(dir.path(), 3, &digest)?, CODE);
    assert!(!chunk_matches(CLIENT, &digest));
    assert!(read_chunk(dir.path(), 3, &Sha256::digest(CLIENT)).is_err());
    assert!(!chunk_matches(&[], &Sha256::digest([])));
    let file = fs::File::create(path)?;
    file.set_len(u64::try_from(CHUNK_SIZE)? + 1)?;
    assert!(read_chunk(dir.path(), 3, &digest).is_err());
    Ok(())
}
