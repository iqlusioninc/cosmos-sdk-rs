//! Restore an SDK snapshot into a private directory, then publish it once.
//!
//! Applications supply a checked stream of snapshot items and an IAVL database.
//! [`Stage`] tracks the store and extension boundaries. After [`Stage::finish`]
//! the caller closes and reopens the database, checks both Wasm inventories
//! against the restored trees and supplies the persisted and working roots.
//! Dropping either intermediate value discards the staged directory.

mod chunks;
mod code;
mod files;
pub mod wire;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, ensure};
use cosmos_sdk_version::SdkVersion;
use tempfile::TempDir;

pub use chunks::{CHUNK_SIZE, ChunkHashes, ChunkWriter, chunk_matches, read_chunk};
pub use code::{
    CODE_BYTES_MAX, CODE_EXTENSIONS, code_hash, code_range, read_code, read_code_with_limit,
};
pub use files::{decode_gzip_extension, open_snapshot_file, read_snapshot_file};

/// Maximum decoded bytes accepted by the offline SDK dump adapters.
pub const DECODED_BYTES_MAX: u64 = 256 << 30;

/// Store node counts and distinct code hashes in a verified snapshot.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Inventory {
    /// Number of exported IAVL nodes, including inner nodes.
    pub nodes: BTreeMap<String, u64>,
    /// File checksums by extension, including empty mounted code stores.
    pub codes: BTreeMap<String, BTreeSet<[u8; 32]>>,
}

fn require_absent(destination: &Path) -> Result<()> {
    match fs::symlink_metadata(destination) {
        Ok(_) => anyhow::bail!("{} already exists", destination.display()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn private_directory(destination: &Path, prefix: &str) -> Result<TempDir> {
    let parent = destination
        .parent()
        .context("output directory needs a parent")?;
    let mut temp = tempfile::Builder::new();
    temp.prefix(prefix);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        temp.permissions(fs::Permissions::from_mode(0o700));
    }
    let temp = temp.tempdir_in(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })?;
    Ok(temp)
}

/// Private staging for an SDK dump written across several calls.
/// Dropping a pending dump removes its files.
#[derive(Debug)]
pub struct PendingDump {
    temp: TempDir,
    destination: PathBuf,
}

impl PendingDump {
    /// Reserve a private sibling directory for the new dump.
    ///
    /// # Errors
    /// Returns an error for an existing destination or an inaccessible parent.
    pub fn new(destination: &Path) -> Result<Self> {
        require_absent(destination)?;
        Ok(Self {
            temp: private_directory(destination, ".sdk-dump-")?,
            destination: destination.to_owned(),
        })
    }

    /// The private directory for numbered chunks and the SDK descriptor.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.temp.path()
    }

    /// Publish a completed dump. The caller is responsible for its contents.
    ///
    /// # Errors
    /// Returns an error if exclusive publication fails, including if a
    /// competing writer already published a dump at this height.
    pub fn publish(self) -> Result<()> {
        publish(self.temp.path(), &self.destination)?;
        drop(self.temp.keep());
        Ok(())
    }

    /// Remove an incomplete dump and report cleanup errors.
    ///
    /// # Errors
    /// Returns an error if the private directory cannot be removed.
    pub fn discard(self) -> Result<()> {
        Ok(self.temp.close()?)
    }
}

/// Create an SDK dump privately beside its destination. Publish only after
/// the writer finishes, without replacing a directory that appeared meanwhile.
///
/// # Errors
/// Returns the writer's error or an error creating or publishing the dump.
/// A failed attempt drops the private directory and leaves the destination alone.
pub fn write_dump<T>(destination: &Path, write: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    let dump = PendingDump::new(destination)?;
    let result = write(dump.path())?;
    dump.publish()?;
    Ok(result)
}

struct Directory {
    temp: TempDir,
    destination: PathBuf,
    height: i64,
    root: [u8; 32],
    inventory: Inventory,
}

enum Section {
    Initial,
    Store { name: String, nodes: u64 },
    Extension(String),
}

/// A new import under a private sibling of the destination directory.
pub struct Stage {
    dir: Directory,
    remaining: BTreeSet<String>,
    current: Section,
}

impl Stage {
    /// Start an import from a checked stream of the specified format.
    /// Supply the exact mounted IAVL store names and the app hash from
    /// the verified header at the *following* height.
    ///
    /// # Errors
    /// Rejects mismatched formats, invalid heights, hashes or store lists,
    /// existing destinations and failures to create a private directory.
    pub fn new(
        sdk: SdkVersion,
        format: u32,
        height: i64,
        app_hash: &[u8],
        stores: &[&str],
        state: &Path,
    ) -> Result<Self> {
        // Match the dump CLI's error order. Check the directory entry itself,
        // including a dangling link. Publication still uses NOREPLACE.
        require_absent(state)?;
        ensure!(
            sdk.snapshot_format() == format,
            "unexpected snapshot format {format} for {sdk}"
        );
        ensure!(height > 0, "invalid snapshot height");
        let root = app_hash.try_into().context("invalid app hash")?;
        let mut remaining = BTreeSet::new();
        for &name in stores {
            ensure!(
                !name.is_empty() && remaining.insert(name.to_owned()),
                "invalid or duplicate store {name}"
            );
        }
        ensure!(!remaining.is_empty(), "missing store list");
        let temp = private_directory(state, ".sdk-restore-")?;
        Ok(Self {
            dir: Directory {
                temp,
                destination: state.to_owned(),
                height,
                root,
                inventory: Inventory::default(),
            },
            remaining,
            current: Section::Initial,
        })
    }

    /// Directory in which to create the database.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.dir.temp.path()
    }

    fn close_section(&mut self) {
        if let Section::Store { name, nodes } =
            std::mem::replace(&mut self.current, Section::Initial)
        {
            self.dir.inventory.nodes.insert(name, nodes);
        }
    }

    /// Expect subsequent IAVL nodes to belong to this store.
    ///
    /// # Errors
    /// Rejects unmounted, repeated or late stores.
    pub fn start_store(&mut self, name: &str) -> Result<()> {
        ensure!(
            self.dir.inventory.codes.is_empty(),
            "store {name} after an extension"
        );
        ensure!(
            self.remaining.remove(name),
            "unexpected or duplicate store {name}"
        );
        self.close_section();
        self.current = Section::Store {
            name: name.to_owned(),
            nodes: 0,
        };
        Ok(())
    }

    /// Count one node in the current store without inspecting its contents.
    ///
    /// # Errors
    /// Rejects nodes outside stores and counter overflow.
    pub fn count_node(&mut self) -> Result<()> {
        let Section::Store { nodes, .. } = &mut self.current else {
            anyhow::bail!("node outside a store");
        };
        *nodes = nodes.checked_add(1).context("node count overflow")?;
        Ok(())
    }

    fn complete(&self) -> Result<()> {
        if let Some(missing) = self.remaining.first() {
            anyhow::bail!("missing store {missing}");
        }
        Ok(())
    }

    /// Start a format-1 Wasm code extension after the final store.
    ///
    /// # Errors
    /// Rejects unknown or duplicate extensions, a missing store or directory errors.
    pub fn start_extension(&mut self, name: &str, format: u32) -> Result<()> {
        self.complete()?;
        ensure!(
            CODE_EXTENSIONS.contains(&name) && format == 1,
            "unknown extension {name} format {format}"
        );
        self.close_section();
        ensure!(
            self.dir.inventory.nodes.contains_key(name),
            "extension without store {name}"
        );
        ensure!(
            !self.dir.inventory.codes.contains_key(name),
            "extension {name} twice"
        );
        fs::create_dir(self.path().join(name))?;
        self.dir
            .inventory
            .codes
            .insert(name.to_owned(), BTreeSet::new());
        self.current = Section::Extension(name.to_owned());
        Ok(())
    }

    /// Decode and store a single gzip payload by its uncompressed SHA-256.
    ///
    /// # Errors
    /// Rejects out-of-order, duplicate, malformed or oversized code and I/O errors.
    pub fn add_payload(&mut self, payload: &[u8]) -> Result<()> {
        let Section::Extension(name) = &self.current else {
            anyhow::bail!("payload outside an extension");
        };
        let hashes = self
            .dir
            .inventory
            .codes
            .get_mut(name)
            .context("missing extension")?;
        code::write(self.dir.temp.path(), name, hashes, payload)
    }

    /// Seal the item stream after the IAVL importer has computed its commit.
    ///
    /// # Errors
    /// Rejects a missing store, wrong committed height or untrusted root.
    pub fn finish(mut self, height: i64, app_hash: &[u8]) -> Result<Verified> {
        self.complete()?;
        self.close_section();
        ensure!(
            height == self.dir.height,
            "unexpected snapshot commit height"
        );
        ensure!(
            self.dir.root == app_hash,
            "the snapshot's app hash is {}, expected {}",
            hex::encode_upper(app_hash),
            hex::encode_upper(self.dir.root)
        );
        let mut pending = BTreeSet::new();
        for name in CODE_EXTENSIONS {
            if self.dir.inventory.nodes.contains_key(name) {
                self.dir.inventory.codes.entry(name.to_owned()).or_default();
                pending.insert(name);
            }
        }
        Ok(Verified {
            dir: self.dir,
            pending,
        })
    }
}

/// A staged database whose in-memory commit matches the trusted root.
/// Check code references and persisted roots before installation.
pub struct Verified {
    dir: Directory,
    pending: BTreeSet<&'static str>,
}

impl Verified {
    /// Directory whose database must be reopened before publication.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.dir.temp.path()
    }

    /// Compare the entire [`code_range`] of a mounted store against its files.
    ///
    /// # Errors
    /// Rejects unmounted or repeated checks, database errors, malformed hashes,
    /// missing code and unreferenced payloads.
    pub fn check_code(
        &mut self,
        name: &str,
        entries: impl IntoIterator<Item = Result<(Vec<u8>, Vec<u8>)>>,
    ) -> Result<()> {
        ensure!(self.pending.contains(name), "unexpected code store {name}");
        let expected = self
            .dir
            .inventory
            .codes
            .get(name)
            .context("missing extension")?;
        code::compare(name, expected, entries)?;
        self.pending.remove(name);
        Ok(())
    }

    /// Publish after closing the reopened database. Supply its last commit
    /// and the independently computed working hash.
    ///
    /// # Errors
    /// Fails on unchecked code stores, changed roots or height, or if the
    /// destination appeared during restore.
    pub fn publish(self, height: i64, app_hash: &[u8], working: &[u8]) -> Result<Inventory> {
        ensure!(
            self.pending.is_empty(),
            "unchecked code stores: {:?}",
            self.pending
        );
        ensure!(
            height == self.dir.height && self.dir.root == app_hash,
            "restored commit changed on reopen"
        );
        ensure!(
            self.dir.root == working,
            "restored store roots disagree with commit"
        );
        publish(self.path(), &self.dir.destination)?;
        drop(self.dir.temp.keep());
        Ok(self.dir.inventory)
    }
}

// No check-then-rename fallback: an empty directory created during an
// import belongs to its creator even if it has no files in it yet.
#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn publish(from: &Path, to: &Path) -> Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)
        .with_context(|| format!("publish state in {}", to.display()))?;
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
fn publish(_: &Path, _: &Path) -> Result<()> {
    anyhow::bail!("atomic directory publication unavailable on this platform")
}
