//! Stream an immutable IAVL view and its Wasm code into an SDK format-3 dump.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, ensure};
use cosmos_sdk_snapshots::wire::proto::snapshot_item::Item;
use cosmos_sdk_snapshots::wire::proto::{
    SnapshotExtensionMeta, SnapshotExtensionPayload, SnapshotIavlItem, SnapshotStoreItem,
};
use cosmos_sdk_snapshots::wire::{COMPRESSION_LEVEL, CURRENT_FORMAT, Snapshot, write_item};
use flate2::Compression;
use flate2::write::{GzEncoder, ZlibEncoder};
use multistore::{Store, VersionPin};
use prost::Message as _;

use crate::DESCRIPTOR_FILE;
use cosmos_sdk_snapshots::{
    CHUNK_SIZE, CODE_EXTENSIONS, ChunkWriter, code_hash, code_range, read_code, write_dump,
};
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
        let chunks = ChunkWriter::new(dir, CHUNK_SIZE, cancel);
        let zlib = ZlibEncoder::new(chunks, Compression::new(COMPRESSION_LEVEL));
        // The nodes are small.
        let mut out = BufWriter::with_capacity(1 << 16, zlib);
        write_items(&self.view, self.height, &mut out)?;
        for name in CODE_EXTENSIONS {
            if self.view.has_store(name) {
                self.write_code(name, state, &mut out, cancel)?;
            }
        }
        let zlib = out.into_inner().map_err(io::IntoInnerError::into_error)?;
        let summary = zlib.finish()?.finish()?;
        let snapshot = Snapshot {
            height: self.height,
            format: CURRENT_FORMAT,
            chunks: u32::try_from(summary.chunk_hashes.len())?,
            hash: summary.hash,
            chunk_hashes: summary.chunk_hashes,
        };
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
        write_item(
            out,
            Item::Extension(SnapshotExtensionMeta {
                name: name.to_owned(),
                format: CODE_FORMAT,
            }),
        )?;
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
            write_item(
                out,
                Item::ExtensionPayload(SnapshotExtensionPayload { payload }),
            )?;
        }
        Ok(())
    }
}

/// Write the SDK store boundaries and post-order IAVL nodes, uncompressed.
/// The caller appends any application extensions to this stream.
///
/// # Errors
/// Reports an unavailable tree version, bad node, oversized item or I/O error.
pub fn write_items(store: &Store, height: u64, out: &mut impl Write) -> Result<u64> {
    let version = i64::try_from(height)?;
    let mut nodes = 0_u64;
    for (name, exporter) in store.export(version)? {
        write_item(out, Item::Store(SnapshotStoreItem { name }))?;
        for node in exporter {
            let node = node?;
            write_item(
                out,
                Item::Iavl(SnapshotIavlItem {
                    key: node.key,
                    value: node.value,
                    version: node.version,
                    height: i32::from(node.height),
                }),
            )?;
            nodes += 1;
        }
    }
    Ok(nodes)
}
