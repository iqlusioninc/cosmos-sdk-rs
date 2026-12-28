//! SDK snapshot descriptors and length-delimited protobuf streams.
//!
//! Format 2 is accepted for the legacy manager. Offline dumps require
//! format 3. In either case the application must verify the restored state
//! against a trusted header before publication.

pub mod proto;
mod reader;
mod stream;

use prost::Message as _;
use std::io;

pub use reader::{DUMP_DESCRIPTOR_FILE, METADATA_BYTES_MAX, SnapshotItems};
pub use stream::{ItemStream, read_item, read_item_buffered, write_item};

/// Snapshot format produced and accepted (Go `types.CurrentFormat`).
pub const CURRENT_FORMAT: u32 = 3;
/// Legacy Cosmos SDK v0.46 snapshots use the same item framing.
/// Restore the exported node versions to preserve their IAVL roots.
pub const FORMAT_V046: u32 = 2;
/// zlib level (Go `snapshotCompressionLevel`).
pub const COMPRESSION_LEVEL: u32 = 7;
/// Largest accepted item in bytes, matching the Go 64 MB limit.
pub const MAX_ITEM_SIZE: usize = 64_000_000;

/// Errors shared by network offers, local dumps and stream consumers.
#[derive(Debug)]
pub enum Error {
    /// Unsupported snapshot format.
    UnknownFormat(u32),
    /// Malformed descriptor or metadata.
    InvalidMetadata(String),
    /// Chunk index whose payload must be fetched again.
    ChunkHashMismatch(u32),
    /// Malformed item or trailer.
    Decode(String),
    /// Filesystem or decompression error.
    Io(io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownFormat(format) => write!(f, "unknown snapshot format {format}"),
            Self::InvalidMetadata(m) => write!(f, "invalid snapshot metadata: {m}"),
            Self::ChunkHashMismatch(i) => write!(f, "chunk {i} hash mismatch"),
            Self::Decode(m) => write!(f, "snapshot decode: {m}"),
            Self::Io(e) => write!(f, "snapshot io: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Results from parsing or checking SDK snapshots.
pub type Result<T> = core::result::Result<T, Error>;

/// Snapshot descriptor (Go `types.Snapshot`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Height.
    pub height: u64,
    /// Format.
    pub format: u32,
    /// Number of chunks.
    pub chunks: u32,
    /// SHA-256 over all chunk bytes.
    pub hash: Vec<u8>,
    /// SHA-256 of each chunk.
    pub chunk_hashes: Vec<Vec<u8>>,
}

impl Snapshot {
    /// ABCI `Snapshot.metadata`: the protobuf `Metadata`.
    #[must_use]
    pub fn metadata_bytes(&self) -> Vec<u8> {
        proto::Metadata {
            chunk_hashes: self.chunk_hashes.clone(),
        }
        .encode_to_vec()
    }

    /// From the ABCI snapshot fields (Go `SnapshotFromABCI`).
    ///
    /// # Errors
    /// Rejects oversized or malformed protobuf metadata.
    pub fn from_abci(
        height: u64,
        format: u32,
        chunks: u32,
        hash: Vec<u8>,
        metadata: &[u8],
    ) -> Result<Self> {
        if metadata.len() > reader::METADATA_BYTES_MAX {
            return Err(Error::InvalidMetadata(
                "snapshot metadata exceeds limit".into(),
            ));
        }
        let metadata =
            proto::Metadata::decode(metadata).map_err(|e| Error::InvalidMetadata(e.to_string()))?;
        Ok(Self {
            height,
            format,
            chunks,
            hash,
            chunk_hashes: metadata.chunk_hashes,
        })
    }

    /// The SDK descriptor stored alongside the numbered chunk files.
    #[must_use]
    pub fn to_proto(&self) -> proto::Snapshot {
        proto::Snapshot {
            height: self.height,
            format: self.format,
            chunks: self.chunks,
            hash: self.hash.clone(),
            metadata: Some(proto::Metadata {
                chunk_hashes: self.chunk_hashes.clone(),
            }),
        }
    }

    fn from_proto(p: proto::Snapshot) -> Self {
        Self {
            height: p.height,
            format: p.format,
            chunks: p.chunks,
            hash: p.hash,
            chunk_hashes: p.metadata.map(|m| m.chunk_hashes).unwrap_or_default(),
        }
    }
}

/// Check whether a format uses the supported store and IAVL encoding.
///
/// # Errors
/// Rejects all versions except 2 and 3.
pub fn check_format(format: u32) -> Result<()> {
    if matches!(format, CURRENT_FORMAT | FORMAT_V046) {
        Ok(())
    } else {
        Err(Error::UnknownFormat(format))
    }
}
