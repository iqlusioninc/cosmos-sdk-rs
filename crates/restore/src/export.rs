//! Stream an immutable IAVL view and its Wasm code into an SDK format-3 dump.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, ensure};
use flate2::Compression;
use flate2::write::{GzEncoder, ZlibEncoder};
use multistore::{Store, VersionPin};
use prost::Message as _;
use sha2::{Digest as _, Sha256};
use snapshots::proto::snapshot_item::Item;
use snapshots::proto::{SnapshotExtensionMeta, SnapshotExtensionPayload, SnapshotItem};
use snapshots::{CHUNK_SIZE, COMPRESSION_LEVEL, CURRENT_FORMAT, Snapshot};

use crate::DESCRIPTOR_FILE;
use cosmos_sdk_snapshots::{CODE_EXTENSIONS, code_hash, code_range, read_code, write_dump};
use cosmos_sdk_version::SdkVersion;

const CODE_FORMAT: u32 = 1;

/// A committed application view held against pruning while later blocks run.
#[derive(Debug)]
pub struct Source {
    view: Store,
    height: u64,
    _pin: VersionPin,
}

impl Source {
    /// Pin the latest committed height and open its read-only view.
    ///
    /// # Errors
    /// Rejects older SDK formats and stores without a readable committed height.
    pub fn new(sdk: SdkVersion, store: &Store) -> Result<Self> {
        ensure!(
            sdk.snapshot_format() == CURRENT_FORMAT,
            "unsupported snapshot format for {sdk}"
        );
        let version = store.version();
        ensure!(version > 0, "no committed snapshot height");
        let pin = store.pin_version(version);
        Ok(Self {
            view: store.view_at(version)?,
            height: u64::try_from(version)?,
            _pin: pin,
        })
    }

    /// Height of the pinned view.
    #[must_use]
    pub const fn height(&self) -> u64 {
        self.height
    }

    /// Publish a complete dump to a new directory. The application supplies
    /// the directory containing its local code and a cancellation flag.
    ///
    /// # Errors
    /// Fails on cancellation, I/O errors, a missing or mismatched binary,
    /// an inconsistent store or an occupied destination.
    pub fn write(&self, state: &Path, destination: &Path, cancel: &AtomicBool) -> Result<Snapshot> {
        ensure!(!cancel.load(Ordering::Relaxed), "snapshot cancelled");
        write_dump(destination, |dir| self.write_into(state, dir, cancel))
    }

    fn write_into(&self, state: &Path, dir: &Path, cancel: &AtomicBool) -> Result<Snapshot> {
        let chunks = Chunks::new(dir, CHUNK_SIZE, cancel);
        let zlib = ZlibEncoder::new(chunks, Compression::new(COMPRESSION_LEVEL));
        // The nodes are small.
        let mut out = BufWriter::with_capacity(1 << 16, zlib);
        snapshots::write_items(&self.view, self.height, &mut out)?;
        for name in CODE_EXTENSIONS {
            if self.view.has_store(name) {
                self.write_code(name, state, &mut out, cancel)?;
            }
        }
        let zlib = out.into_inner().map_err(io::IntoInnerError::into_error)?;
        let snapshot = zlib.finish()?.finish(self.height)?;
        File::create_new(dir.join(DESCRIPTOR_FILE))?
            .write_all(&snapshot.to_proto().encode_to_vec())?;
        ensure!(!cancel.load(Ordering::Relaxed), "snapshot cancelled");
        Ok(snapshot)
    }

    fn write_code(
        &self,
        name: &str,
        state: &Path,
        out: &mut impl Write,
        cancel: &AtomicBool,
    ) -> Result<()> {
        let mut write = |item| {
            let item = SnapshotItem { item: Some(item) };
            if item.encoded_len() > snapshots::MAX_ITEM_SIZE {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "oversized snapshot item",
                ));
            }
            out.write_all(&item.encode_length_delimited_to_vec())
        };
        write(Item::Extension(SnapshotExtensionMeta {
            name: name.to_owned(),
            format: CODE_FORMAT,
        }))?;
        // Several Wasm IDs may reference the same binary. Match the SDK
        // importer's reference set and emit each checksum exactly once.
        let (lower, upper) = code_range(name)?;
        let tree = self.view.get_store(name)?.tree();
        let mut hashes = BTreeSet::new();
        for entry in tree.iter(Some(&lower), Some(&upper)) {
            ensure!(!cancel.load(Ordering::Relaxed), "snapshot cancelled");
            let entry = entry?;
            hashes.insert(code_hash(name, &entry.key, &entry.value)?);
        }
        for hash in hashes {
            ensure!(!cancel.load(Ordering::Relaxed), "snapshot cancelled");
            let code = read_code(state, name, &hash)?;
            let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
            gzip.write_all(&code)?;
            let payload = gzip.finish()?;
            write(Item::ExtensionPayload(SnapshotExtensionPayload { payload }))?;
        }
        Ok(())
    }
}

/// Cuts what is written into files of the same size, named `0`, `1`, ...
struct Chunks<'a> {
    dir: &'a Path,
    size: usize,
    cancel: &'a AtomicBool,
    /// The current one, and how much fits into it.
    file: Option<(File, usize)>,
    hash: Sha256,
    all: Sha256,
    hashes: Vec<Vec<u8>>,
}

impl<'a> Chunks<'a> {
    fn new(dir: &'a Path, size: usize, cancel: &'a AtomicBool) -> Self {
        Self {
            dir,
            size,
            cancel,
            file: None,
            hash: Sha256::new(),
            all: Sha256::new(),
            hashes: vec![],
        }
    }

    fn close(&mut self) {
        if self.file.take().is_some() {
            let hash = core::mem::take(&mut self.hash).finalize();
            self.hashes.push(hash.to_vec());
        }
    }

    fn finish(mut self, height: u64) -> Result<Snapshot> {
        self.close();
        Ok(Snapshot {
            height,
            format: CURRENT_FORMAT,
            chunks: u32::try_from(self.hashes.len())?,
            hash: self.all.finalize().to_vec(),
            chunk_hashes: self.hashes,
        })
    }
}

impl Write for Chunks<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("cancelled"));
        }
        if bytes.is_empty() {
            return Ok(0);
        }
        let (file, room) = if let Some(file) = &mut self.file {
            file
        } else {
            let file = File::create_new(self.dir.join(self.hashes.len().to_string()))?;
            self.file.insert((file, self.size))
        };
        let written = file.write(&bytes[..bytes.len().min(*room)])?;
        *room -= written;
        let is_full = *room == 0;
        self.hash.update(&bytes[..written]);
        self.all.update(&bytes[..written]);
        if is_full {
            self.close();
        }
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail by panicking")]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn cuts_chunks_of_the_same_size() {
        for (length, chunks) in [(0u8, 0), (1, 1), (4, 1), (5, 2), (8, 2), (9, 3)] {
            let dir = tempfile::tempdir().unwrap();
            let bytes: Vec<u8> = (0..length).collect();
            let cancel = AtomicBool::new(false);
            let mut out = Chunks::new(dir.path(), 4, &cancel);
            for part in bytes.chunks(3) {
                out.write_all(part).unwrap();
            }
            let snapshot = out.finish(7).unwrap();
            assert_eq!((snapshot.height, snapshot.chunks), (7, chunks));
            assert_eq!(snapshot.hash, Sha256::digest(&bytes).to_vec());
            let hashes = snapshot.chunk_hashes;
            for (i, chunk) in bytes.chunks(4).enumerate() {
                assert_eq!(fs::read(dir.path().join(i.to_string())).unwrap(), chunk);
                assert_eq!(hashes[i], Sha256::digest(chunk).to_vec());
            }
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), hashes.len());
        }
    }
}
