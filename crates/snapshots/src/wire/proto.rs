//! Protobuf messages in `cosmos.store.snapshots.v1`.

/// `Snapshot`.
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct Snapshot {
    /// Height.
    #[prost(uint64, tag = "1")]
    pub height: u64,
    /// Format.
    #[prost(uint32, tag = "2")]
    pub format: u32,
    /// Number of chunks.
    #[prost(uint32, tag = "3")]
    pub chunks: u32,
    /// SHA-256 of all chunks.
    #[prost(bytes = "vec", tag = "4")]
    pub hash: Vec<u8>,
    /// Chunk hashes.
    #[prost(message, optional, tag = "5")]
    pub metadata: Option<Metadata>,
}

/// `Metadata`.
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct Metadata {
    /// SHA-256 of each chunk.
    #[prost(bytes = "vec", repeated, tag = "1")]
    pub chunk_hashes: Vec<Vec<u8>>,
}

/// `SnapshotItem`.
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct SnapshotItem {
    /// The item.
    #[prost(oneof = "snapshot_item::Item", tags = "1, 2, 3, 4")]
    pub item: Option<snapshot_item::Item>,
}

/// Nested types of [`SnapshotItem`].
pub mod snapshot_item {
    /// `SnapshotItem.item`.
    #[derive(Clone, PartialEq, ::prost::Oneof)]
    pub enum Item {
        /// Store header.
        #[prost(message, tag = "1")]
        Store(super::SnapshotStoreItem),
        /// IAVL export node.
        #[prost(message, tag = "2")]
        Iavl(super::SnapshotIavlItem),
        /// Extension header.
        #[prost(message, tag = "3")]
        Extension(super::SnapshotExtensionMeta),
        /// Extension payload.
        #[prost(message, tag = "4")]
        ExtensionPayload(super::SnapshotExtensionPayload),
    }
}

/// `SnapshotStoreItem`.
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct SnapshotStoreItem {
    /// Store name.
    #[prost(string, tag = "1")]
    pub name: String,
}

/// `SnapshotIAVLItem`.
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct SnapshotIavlItem {
    /// Key.
    #[prost(bytes = "vec", tag = "1")]
    pub key: Vec<u8>,
    /// Value (leaves only).
    #[prost(bytes = "vec", tag = "2")]
    pub value: Vec<u8>,
    /// Node version.
    #[prost(int64, tag = "3")]
    pub version: i64,
    /// Node height.
    #[prost(int32, tag = "4")]
    pub height: i32,
}

/// `SnapshotExtensionMeta`.
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct SnapshotExtensionMeta {
    /// Extension name.
    #[prost(string, tag = "1")]
    pub name: String,
    /// Extension format.
    #[prost(uint32, tag = "2")]
    pub format: u32,
}

/// `SnapshotExtensionPayload`.
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct SnapshotExtensionPayload {
    /// Payload.
    #[prost(bytes = "vec", tag = "1")]
    pub payload: Vec<u8>,
}
