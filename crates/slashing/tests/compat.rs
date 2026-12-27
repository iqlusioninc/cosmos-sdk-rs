//! Cross-fork fixtures for x/slashing keys, window positions and bitsets.

use cosmos_sdk_slashing::{CHUNK_BYTES, Chunk, MissedBlocks};
use cosmos_sdk_version::{CelestiaSdk as C, SdkVersion};

#[test]
fn same_validator_and_index_have_four_distinct_interpretations()
-> Result<(), Box<dyn std::error::Error>> {
    let address = [0xab, 0xcd];
    for (sdk, prefix, suffix, index, next) in [
        (SdkVersion::Celestia(C::V0_46), 2, 1025_i64, 3, 10),
        (SdkVersion::Celestia(C::V0_52_12), 0x12, 1, 3, 10),
        (SdkVersion::OsmosisV0_50_14V30, 0x10, 1, 4, 9),
        (SdkVersion::UpstreamV0_53_9, 2, 1, 3, 10),
    ] {
        let layout = MissedBlocks::for_sdk(sdk);
        let key = layout.key(&address, 1025)?;
        assert_eq!(&key[..4], &[prefix, 2, 0xab, 0xcd]);
        assert_eq!(&key[4..], &suffix.to_le_bytes());
        assert_eq!(layout.validator_prefix(&address)?, &key[..4]);
        let position = layout.position(6, 20, 10, 9).ok_or("empty window")?;
        assert_eq!(position.index, index);
        assert_eq!(position.next_offset, next);
        assert!(layout.position(0, 20, 10, 9).is_none());
        assert!(layout.key(&[0; 256], 1).is_err());
    }
    Ok(())
}

#[test]
fn every_collections_era_celestia_binary_uses_the_migrated_prefix() {
    for tag in [
        C::V0_50Celestia1_29,
        C::V0_50Celestia1_31,
        C::V0_51_8,
        C::V0_52_1,
        C::V0_52_6,
        C::V0_52_8,
        C::V0_52_12,
    ] {
        let layout = MissedBlocks::for_sdk(SdkVersion::Celestia(tag));
        assert_eq!(layout.prefix(), 0x12);
        assert_eq!(layout.votes_per_key(), 1024);
    }
}

#[test]
fn relative_height_and_offset_boundaries() -> Result<(), &'static str> {
    let relative = MissedBlocks::OsmosisBitmap;
    assert!(relative.position(10, 2, 3, 0).is_none());
    assert_eq!(
        relative
            .position(10, 42, 42, 7)
            .ok_or("empty window")?
            .index,
        0
    );
    let offset = MissedBlocks::CelestiaBitmap;
    assert_eq!(
        offset
            .position(4, 1, 0, i64::MAX)
            .ok_or("empty window")?
            .next_offset,
        i64::MIN
    );
    assert_eq!(
        offset
            .position(-1, 1, 0, i64::MIN)
            .ok_or("empty window")?
            .index,
        0
    );
    Ok(())
}

#[test]
fn bit_order_and_idempotent_changes() -> Result<(), cosmos_sdk_slashing::InvalidChunk> {
    let mut chunk = Chunk::default();
    for (bit, byte, mask) in [(0, 15, 1), (63, 8, 128), (64, 23, 1), (1023, 128, 128)] {
        assert!(!chunk.get(bit)?);
        assert!(chunk.set(bit, true)?);
        assert_eq!(chunk.encode()[byte], mask);
        assert!(!chunk.set(bit, true)?);
        let copy = Chunk::from_canonical(&chunk.encode())?;
        assert!(copy.get(bit)?);
        assert!(chunk.set(bit, false)?);
        assert_eq!(chunk, Chunk::default());
    }
    assert!(chunk.get(1024).is_err());
    assert!(chunk.set(usize::MAX, true).is_err());
    assert_eq!(chunk, Chunk::default());
    Ok(())
}

#[test]
fn record_readers_preserve_their_respective_input_contracts()
-> Result<(), cosmos_sdk_slashing::InvalidChunk> {
    let mut raw = [0; CHUNK_BYTES];
    raw[..8].copy_from_slice(&1_u64.to_be_bytes());
    raw[15] = 1;
    raw[23] = 1;
    let fixed = Chunk::from_fixed(&raw)?;
    assert_eq!(fixed.encode(), raw);
    assert!(Chunk::from_canonical(&raw).is_err());
    let padded = Chunk::from_bitset(&raw[..16])?;
    assert!(padded.get(0)?);
    assert!(!padded.get(64)?);
    assert_eq!(Chunk::from_bitset(&raw)?, padded);
    assert_eq!(Chunk::from_canonical(&padded.encode())?, padded);
    assert!(Chunk::from_bitset(&raw[..15]).is_err());
    assert!(Chunk::from_fixed(&raw[..16]).is_err());
    raw[..8].copy_from_slice(&u64::MAX.to_be_bytes());
    assert!(Chunk::from_bitset(&raw[..16]).is_err());
    assert!(Chunk::from_bitset(&raw)?.get(64)?);
    assert!(Chunk::from_canonical(&raw).is_err());
    Ok(())
}
