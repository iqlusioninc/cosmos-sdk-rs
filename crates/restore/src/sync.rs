//! Exchange SDK format-3 snapshots as numbered ABCI chunks.
//!
//! A descriptor and its chunks come from an untrusted peer. Keep them
//! private until the imported database matches a separately verified
//! height and app hash, including the chain's code inventories.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};
use cosmos_sdk_snapshots::PendingDump;
use cosmos_sdk_snapshots::wire::{CURRENT_FORMAT, Snapshot};
use cosmos_sdk_version::SdkVersion;
use multistore::StoreOptions;
use prost::Message as _;

use crate::{DESCRIPTOR_FILE, Restored, restore_for_sdk};

/// An ABCI snapshot advertisement.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Description {
    /// Height of the committed state.
    pub height: u64,
    /// SDK snapshot format.
    pub format: u32,
    /// Number of consecutive chunks.
    pub chunks: u32,
    /// SHA-256 of the concatenated chunk bytes.
    pub hash: Vec<u8>,
    /// SDK-encoded per-chunk hashes.
    pub metadata: Vec<u8>,
}

impl From<Snapshot> for Description {
    fn from(snapshot: Snapshot) -> Self {
        Self {
            metadata: snapshot.metadata_bytes(),
            height: snapshot.height,
            format: snapshot.format,
            chunks: snapshot.chunks,
            hash: snapshot.hash,
        }
    }
}

/// List published dumps under decimal heights, newest first. A staging
/// directory is never advertised.
///
/// # Errors
/// Returns an error for a malformed descriptor or a directory read failure.
pub fn list(directory: &Path) -> Result<Vec<Description>> {
    if !directory.try_exists()? {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(height) = name.to_str().and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        if entry.file_type()?.is_dir()
            && name == height.to_string().as_str()
            && entry.path().join(DESCRIPTOR_FILE).try_exists()?
        {
            found.push(Snapshot::open_dump(&entry.path(), height)?.into());
        }
    }
    found.sort_by_key(|offer: &Description| core::cmp::Reverse(offer.height));
    Ok(found)
}

/// Read one size- and checksum-verified chunk from a published dump.
/// Return None for an unsupported format or a missing chunk.
///
/// # Errors
/// Returns an error for inconsistent, corrupt or unreadable files.
pub fn chunk(directory: &Path, height: u64, format: u32, index: u32) -> Result<Option<Vec<u8>>> {
    if format != CURRENT_FORMAT {
        return Ok(None);
    }
    let dir = directory.join(height.to_string());
    match dir.symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
        Ok(meta) => ensure!(meta.is_dir(), "expected a snapshot directory"),
    }
    if !dir.join(DESCRIPTOR_FILE).try_exists()? {
        return Ok(None);
    }
    let snapshot = Snapshot::open_dump(&dir, height)?;
    Ok(snapshot.read_chunk(&dir, index)?)
}

/// Why a peer offer was declined before writing to disk.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Unsupported by the dump reader or the chosen SDK revision.
    Format(u32),
    /// Malformed or oversized descriptor.
    Invalid(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Format(format) => write!(f, "unsupported snapshot format {format}"),
            Self::Invalid(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for Refusal {}

/// A structurally checked offer. The state it describes is still untrusted.
#[derive(Debug)]
pub struct Offer {
    sdk: SdkVersion,
    snapshot: Snapshot,
}

impl Description {
    /// Check format, height, chunk count and the bounded metadata before
    /// allocating a staging directory.
    ///
    /// # Errors
    /// Returns a refusal that the application can map to its ABCI response.
    pub fn validate(self, sdk: SdkVersion) -> Result<Offer, Refusal> {
        if self.format != CURRENT_FORMAT || self.format != sdk.snapshot_format() {
            return Err(Refusal::Format(self.format));
        }
        let invalid = |err: cosmos_sdk_snapshots::wire::Error| Refusal::Invalid(err.to_string());
        let snapshot = Snapshot::from_abci(
            self.height,
            self.format,
            self.chunks,
            self.hash,
            &self.metadata,
        )
        .map_err(invalid)?;
        snapshot.validate_dump().map_err(invalid)?;
        Ok(Offer { sdk, snapshot })
    }
}

impl Offer {
    /// Start receiving into a fresh private directory. Different offers do
    /// not share a cursor or files, even at the same height.
    ///
    /// # Errors
    /// Returns an error if the directory is unavailable or this height
    /// already has a published snapshot.
    pub fn receive(self, directory: &Path) -> Result<Incoming> {
        fs::create_dir_all(directory)?;
        let dump = PendingDump::new(&directory.join(self.snapshot.height.to_string()))?;
        fs::write(
            dump.path().join(DESCRIPTOR_FILE),
            self.snapshot.to_proto().encode_to_vec(),
        )?;
        Ok(Incoming {
            offer: self,
            dump: Dump::Private(dump),
            next: 0,
            verified: false,
        })
    }

    /// Resume an interrupted installation after publishing the dump.
    /// The application must still establish that its state is empty.
    /// Peer chunks are checked in order, but the published files stay
    /// read-only. Restore independently verifies those files and the root.
    ///
    /// # Errors
    /// The published directory must contain precisely this descriptor.
    pub fn resume(self, directory: &Path) -> Result<Incoming> {
        let path = directory.join(self.snapshot.height.to_string());
        check_published(&path, &self.snapshot)?;
        Ok(Incoming {
            offer: self,
            dump: Dump::Published(path),
            next: 0,
            verified: false,
        })
    }
}

fn check_published(path: &Path, expected: &Snapshot) -> Result<()> {
    ensure!(
        path.symlink_metadata()?.is_dir(),
        "expected a snapshot directory"
    );
    ensure!(
        Snapshot::open_dump(path, expected.height)? == *expected,
        "published snapshot differs from offer"
    );
    Ok(())
}

/// Result of offering a snapshot chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    /// Retry the same index with a correct size and checksum.
    Wrong,
    /// This chunk was accepted. Continue at the next index.
    More,
    /// All chunks are present. Restore can now verify the state.
    Last,
}

#[derive(Debug)]
enum Dump {
    Private(PendingDump),
    Published(PathBuf),
}

/// A single in-progress snapshot. Dropping it discards its private files.
#[derive(Debug)]
pub struct Incoming {
    offer: Offer,
    dump: Dump,
    next: u32,
    verified: bool,
}

impl Incoming {
    pub(super) fn path(&self) -> &Path {
        match &self.dump {
            Dump::Private(dump) => dump.path(),
            Dump::Published(path) => path,
        }
    }

    /// First chunk index still needed.
    #[must_use]
    pub fn next_index(&self) -> u32 {
        self.next
    }

    /// Accept an in-order chunk only after checking its index, size and digest.
    /// A retry never advances the cursor.
    ///
    /// # Errors
    /// Returns an error after the final chunk or on a storage failure.
    pub fn add_at(&mut self, index: u32, bytes: &[u8]) -> Result<Added> {
        let snapshot = &self.offer.snapshot;
        ensure!(self.next < snapshot.chunks, "a chunk after the last");
        if index != self.next || snapshot.verify_chunk(index, bytes).is_err() {
            return Ok(Added::Wrong);
        }
        if let Dump::Private(dump) = &self.dump {
            fs::write(dump.path().join(index.to_string()), bytes)?;
        }
        self.next += 1;
        Ok(if self.next == snapshot.chunks {
            Added::Last
        } else {
            Added::More
        })
    }

    /// Restore into a new database using the application's independently
    /// authenticated height and hash. Success permits subsequent publication
    /// of the received dump. A later failed attempt revokes that permission.
    ///
    /// # Errors
    /// Returns an error for missing chunks, a height mismatch, an invalid
    /// snapshot, an inconsistent state or an unavailable output directory.
    pub fn restore(
        &mut self,
        height: i64,
        app_hash: &[u8],
        stores: &[&str],
        destination: &Path,
        options: StoreOptions,
    ) -> Result<Restored> {
        self.verified = false;
        let snapshot = &self.offer.snapshot;
        ensure!(
            u64::try_from(height)? == snapshot.height,
            "unexpected snapshot height"
        );
        ensure!(self.next == snapshot.chunks, "incomplete snapshot");
        if let Dump::Published(path) = &self.dump {
            check_published(path, snapshot)?;
        }
        let restored = restore_for_sdk(
            self.offer.sdk,
            self.path(),
            height,
            app_hash,
            stores,
            destination,
            options,
        )?;
        self.verified = true;
        Ok(restored)
    }

    /// Publish the received dump under its decimal height after verification.
    /// On a resumed installation, recheck the existing descriptor in place.
    ///
    /// # Errors
    /// Returns an error before successful restore or on a publication conflict.
    pub fn publish(self) -> Result<()> {
        ensure!(
            self.verified,
            "snapshot has not passed restore verification"
        );
        match self.dump {
            Dump::Private(dump) => dump.publish(),
            Dump::Published(path) => check_published(&path, &self.offer.snapshot),
        }
    }

    /// Discard a received dump without publishing it.
    ///
    /// # Errors
    /// Returns an error if removing the staged files fails.
    pub fn discard(self) -> Result<()> {
        match self.dump {
            Dump::Private(dump) => dump.discard(),
            Dump::Published(_) => Ok(()),
        }
    }
}
