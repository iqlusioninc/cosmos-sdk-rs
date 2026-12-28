//! Format-1 Wasm code payloads and their on-chain references.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result, ensure};
use prost::Message as _;
use sha2::{Digest as _, Sha256};

use super::files::{decode_gzip_extension, read_snapshot_file};

/// Extensions whose files must match an authenticated store.
pub const CODE_EXTENSIONS: [&str; 2] = ["08-wasm", "wasm"];

/// Maximum uncompressed bytes per contract or light client.
pub const CODE_BYTES_MAX: usize = 64 << 20;

pub(super) fn write(
    dir: &Path,
    name: &str,
    hashes: &mut BTreeSet<[u8; 32]>,
    payload: &[u8],
) -> Result<()> {
    let code = decode_gzip_extension(payload, CODE_BYTES_MAX)?;
    let hash = Sha256::digest(&code).into();
    ensure!(!hashes.contains(&hash), "duplicate {name} code");
    fs::write(dir.join(name).join(hex::encode(hash)), code)?;
    hashes.insert(hash);
    Ok(())
}

/// Authenticate a code file on every read, even after a successful restore.
///
/// # Errors
/// Fails for unknown extensions, missing, empty, non-regular or oversized files,
/// and when the file no longer matches the expected digest.
pub fn read_code(state: &Path, name: &str, hash: &[u8; 32]) -> Result<Vec<u8>> {
    read_code_with_limit(state, name, hash, CODE_BYTES_MAX)
}

/// Apply the smaller of the VM and snapshot byte limits before allocating.
///
/// # Errors
/// Returns the same errors as [`read_code`] and rejects files above `limit`.
pub fn read_code_with_limit(
    state: &Path,
    name: &str,
    hash: &[u8; 32],
    limit: usize,
) -> Result<Vec<u8>> {
    ensure!(CODE_EXTENSIONS.contains(&name), "unknown code extension");
    let path = state.join(name).join(hex::encode(hash));
    let code = read_snapshot_file(&path, limit.min(CODE_BYTES_MAX))?;
    ensure!(
        <[u8; 32]>::from(Sha256::digest(&code)) == *hash,
        "{name} code checksum mismatch"
    );
    Ok(code)
}

/// Half-open IAVL range of the code references in one store.
///
/// # Errors
/// Rejects unrecognized extensions.
pub fn code_range(name: &str) -> Result<([u8; 1], [u8; 1])> {
    match name {
        "wasm" => Ok(([1], [2])),
        "08-wasm" => Ok(([0], [1])),
        _ => anyhow::bail!("unknown code extension {name}"),
    }
}

// wasmd stores a CodeInfo for each ID. Multiple IDs can reference one binary.
#[derive(Clone, PartialEq, prost::Message)]
struct CodeInfo {
    #[prost(bytes = "vec", tag = "1")]
    code_hash: Vec<u8>,
}

/// Decode one code reference from the application's IAVL store. Both export
/// and import use this check so the sets of required binaries agree.
///
/// # Errors
/// Rejects unknown stores, bad key prefixes and malformed hash values.
pub fn code_hash(name: &str, key: &[u8], value: &[u8]) -> Result<[u8; 32]> {
    let (prefix, _) = code_range(name)?;
    let suffix = key
        .strip_prefix(&prefix)
        .context("invalid code key prefix")?;
    let hash: [u8; 32] = if name == "wasm" {
        CodeInfo::decode(value)?.code_hash.as_slice().try_into()
    } else {
        suffix.try_into()
    }
    .with_context(|| format!("{name}: malformed code hash"))?;
    Ok(hash)
}

pub(super) fn compare(
    name: &str,
    expected: &BTreeSet<[u8; 32]>,
    entries: impl IntoIterator<Item = Result<(Vec<u8>, Vec<u8>)>>,
) -> Result<()> {
    code_range(name)?;
    let mut seen = BTreeSet::new();
    for entry in entries {
        let (key, value) = entry?;
        let hash = code_hash(name, &key, &value)?;
        ensure!(expected.contains(&hash), "missing {name} code");
        seen.insert(hash);
    }
    ensure!(seen.len() == expected.len(), "unreferenced {name} code");
    Ok(())
}
