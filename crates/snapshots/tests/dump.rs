//! Cross-chain SDK dump reader and its compressed and decoded byte bounds.
#![expect(clippy::unwrap_used, reason = "test fixtures should fail loudly")]

use cosmos_sdk_snapshots::wire as snapshots;
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Write as _;
use std::path::Path;

use cosmos_sdk_snapshots::CHUNK_SIZE;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use prost::Message as _;
use snapshots::proto::snapshot_item::Item;
use snapshots::proto::{
    Metadata, Snapshot, SnapshotExtensionMeta, SnapshotExtensionPayload, SnapshotItem,
};
use snapshots::{CURRENT_FORMAT, DUMP_DESCRIPTOR_FILE, SnapshotItems};

fn encode(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

fn write_dump(dir: &Path, bytes: &[u8]) -> Snapshot {
    // Very small chunks split the zlib trailer and item prefixes.
    let mut chunk_hashes = Vec::new();
    for (index, chunk) in bytes.chunks(3).enumerate() {
        fs::write(dir.join(index.to_string()), chunk).unwrap();
        chunk_hashes.push(Sha256::digest(chunk).to_vec());
    }
    let snapshot = Snapshot {
        height: 42,
        format: CURRENT_FORMAT,
        chunks: u32::try_from(chunk_hashes.len()).unwrap(),
        hash: Sha256::digest(bytes).to_vec(),
        metadata: Some(Metadata { chunk_hashes }),
    };
    fs::write(dir.join(DUMP_DESCRIPTOR_FILE), snapshot.encode_to_vec()).unwrap();
    snapshot
}

fn read(dir: &Path, limit: u64) -> snapshots::Result<Vec<Item>> {
    let mut stream = SnapshotItems::open_dump(dir, 42, limit)?;
    let mut out = Vec::new();
    while let Some(item) = stream.next_item()? {
        out.push(item);
    }
    Ok(out)
}

/// Both SDK trailer encodings must fit the same exact decoded byte budget.
#[test]
fn extensions_survive_both_sdk_trailers_with_an_exact_budget() {
    let items = [
        Item::Extension(SnapshotExtensionMeta {
            name: "wasm".into(),
            format: 1,
        }),
        Item::ExtensionPayload(SnapshotExtensionPayload {
            payload: vec![42; 256],
        }),
    ];
    let mut encoded = Vec::new();
    for item in &items {
        SnapshotItem {
            item: Some(item.clone()),
        }
        .encode_length_delimited(&mut encoded)
        .unwrap();
    }
    let limit = u64::try_from(encoded.len()).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut compressed = encode(&encoded);
    write_dump(dir, &compressed);
    assert_eq!(read(dir, limit).unwrap(), items);
    assert!(read(dir, limit - 1).is_err());

    write_dump(dir, &compressed[..compressed.len() - 1]);
    assert!(read(dir, limit).is_err());
    compressed.extend_from_within(compressed.len() - 4..);
    write_dump(dir, &compressed);
    assert_eq!(read(dir, limit).unwrap(), items);
    compressed.push(0);
    write_dump(dir, &compressed);
    assert!(read(dir, limit).is_err());
}

/// A valid per-chunk hash cannot stand in for a correct dump descriptor.
#[test]
fn validates_the_descriptor_and_concatenation_even_when_each_chunk_matches() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let snapshot = write_dump(dir, &encode(&[]));
    assert_eq!(read(dir, 1).unwrap(), Vec::<Item>::new());
    assert!(SnapshotItems::open_dump(dir, 41, 1).is_err());
    let save = |s: &Snapshot| {
        fs::write(dir.join(DUMP_DESCRIPTOR_FILE), s.encode_to_vec()).unwrap();
    };
    let mut bad = snapshot.clone();
    bad.hash[0] ^= 1;
    save(&bad);
    assert!(
        read(dir, 1)
            .unwrap_err()
            .to_string()
            .contains("snapshot hash")
    );
    bad = snapshot.clone();
    bad.metadata.as_mut().unwrap().chunk_hashes[0].pop();
    save(&bad);
    assert!(SnapshotItems::open_dump(dir, 42, 1).is_err());
    bad = snapshot.clone();
    bad.chunks = u32::MAX;
    save(&bad);
    assert!(SnapshotItems::open_dump(dir, 42, 1).is_err());
    save(&snapshot);
    fs::write(dir.join("0"), [0; 3]).unwrap();
    assert!(read(dir, 1).unwrap_err().to_string().contains("chunk 0"));
}

/// Check size limits before accepting a length from disk or from the item stream.
#[test]
fn refuses_oversized_files_and_overflowing_item_lengths() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut prefix = [0x80; 10];
    prefix[9] = 2;
    write_dump(dir, &encode(&prefix));
    assert!(read(dir, 20).unwrap_err().to_string().contains("overflow"));

    let chunk = fs::File::create(dir.join("0")).unwrap();
    chunk
        .set_len(u64::try_from(CHUNK_SIZE).unwrap() + 1)
        .unwrap();
    assert!(read(dir, 20).unwrap_err().to_string().contains("file size"));
    let descriptor = fs::File::create(dir.join(DUMP_DESCRIPTOR_FILE)).unwrap();
    descriptor.set_len((1 << 20) + 1).unwrap();
    assert!(SnapshotItems::open_dump(dir, 42, 1).is_err());
}

/// Only regular chunk files belong to a dump, even when the contents match.
#[cfg(unix)]
#[test]
fn rejects_symlinks_even_when_the_target_matches() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_dump(dir, &encode(&[]));
    let chunk = dir.join("0");
    let target = dir.join("original");
    fs::rename(&chunk, &target).unwrap();
    std::os::unix::fs::symlink(target, chunk).unwrap();
    assert!(read(dir, 1).unwrap_err().to_string().contains("regular"));
}

/// Serving a dump uses the same bounds and checksums as importing it.
#[test]
fn serves_only_chunks_named_and_authenticated_by_the_descriptor() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let bytes = encode(&[]);
    let descriptor = write_dump(dir, &bytes);
    let snapshot = snapshots::Snapshot::open_dump(dir, 42).unwrap();
    assert_eq!(snapshot.to_proto(), descriptor);
    snapshot.validate_dump().unwrap();
    snapshot.verify_chunk(0, &bytes[..3]).unwrap();
    assert!(snapshot.verify_chunk(0, b"changed").is_err());
    for invalid in [&[][..], &vec![0; CHUNK_SIZE + 1]] {
        assert!(matches!(
            snapshot.verify_chunk(0, invalid),
            Err(snapshots::Error::ChunkHashMismatch(0))
        ));
    }
    assert!(snapshot.verify_chunk(snapshot.chunks, &bytes[..3]).is_err());
    assert_eq!(snapshot.read_chunk(dir, 0).unwrap().unwrap(), bytes[..3]);

    fs::write(dir.join(snapshot.chunks.to_string()), b"extra").unwrap();
    assert!(snapshot.read_chunk(dir, snapshot.chunks).unwrap().is_none());
    fs::write(dir.join("0"), b"changed").unwrap();
    assert!(snapshot.read_chunk(dir, 0).is_err());
    fs::remove_file(dir.join("0")).unwrap();
    assert!(snapshot.read_chunk(dir, 0).unwrap().is_none());

    let mut offer = snapshot;
    offer.chunks = 16_385;
    offer.chunk_hashes = vec![vec![0; 32]; 16_385];
    assert!(offer.validate_dump().is_err());
}

#[test]
fn finish_requires_the_caller_to_consume_all_items() -> snapshots::Result<()> {
    let mut raw = Vec::new();
    for n in 0..2 {
        let item = Item::ExtensionPayload(SnapshotExtensionPayload {
            payload: vec![n; 20],
        });
        snapshots::write_item(&mut raw, item)?;
    }
    let compressed = encode(&raw);
    let mut input = snapshots::ItemStream::new(compressed.as_slice());
    assert!(snapshots::read_item(&mut input)?.is_some());
    assert!(input.finish().is_err());
    let mut input = snapshots::ItemStream::new(compressed.as_slice());
    assert!(snapshots::read_item(&mut input)?.is_some());
    assert!(snapshots::read_item(&mut input)?.is_some());
    input.finish()
}

#[test]
fn legacy_offers_keep_their_format_and_cannot_open_as_current_dumps() -> snapshots::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut proto = write_dump(dir.path(), &encode(&[]));
    proto.format = snapshots::FORMAT_V046;
    let metadata = proto.metadata.as_ref().unwrap().encode_to_vec();
    let snapshot = snapshots::Snapshot::from_abci(
        proto.height,
        proto.format,
        proto.chunks,
        proto.hash.clone(),
        &metadata,
    )?;
    assert_eq!(snapshot.metadata_bytes(), metadata);
    assert_eq!(snapshot.to_proto(), proto);
    snapshot.validate()?;
    assert!(matches!(
        snapshot.validate_dump(),
        Err(snapshots::Error::UnknownFormat(2))
    ));
    fs::write(dir.path().join(DUMP_DESCRIPTOR_FILE), proto.encode_to_vec())?;
    assert!(SnapshotItems::open_dump(dir.path(), proto.height, 16).is_err());
    let mut network = SnapshotItems::from_chunks(dir.path(), snapshot, Some(16))?;
    assert_eq!(network.next_item()?, None);
    Ok(())
}
