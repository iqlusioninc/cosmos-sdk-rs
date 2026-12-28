//! Vote writes, height boundaries and signed arithmetic across SDK forks.

use cosmos_sdk_slashing::{Chunk, MissedBlocks, SigningWindow};

#[test]
fn offset_and_height_cursors_write_different_keys_on_unchanged_votes()
-> Result<(), Box<dyn std::error::Error>> {
    for layout in [
        MissedBlocks::BitArray,
        MissedBlocks::UpstreamBitmap,
        MissedBlocks::CelestiaBitmap,
        MissedBlocks::OsmosisBitmap,
    ] {
        let mut chunk = Chunk::default();
        let mut previous = false;
        let mut count = 0;
        for (missed, expected, write) in [
            (false, 0, false),
            (true, 1, true),
            (true, 1, false),
            (false, 0, true),
        ] {
            let update = layout.record(count, previous, missed);
            assert_eq!(update.counter, expected);
            assert_eq!(update.write_vote, write);
            assert_eq!(
                update.write_signing_info,
                write || layout != MissedBlocks::OsmosisBitmap
            );
            if layout != MissedBlocks::BitArray {
                assert_eq!(
                    layout.record_bitmap(&mut chunk, 1024 + 65, count, missed)?,
                    update
                );
                assert_eq!(chunk.get(65)?, missed);
                assert!(!chunk.get(64)?);
            }
            previous = missed;
            count = update.counter;
        }
    }
    Ok(())
}

#[test]
fn invalid_bitmap_positions_do_not_change_the_chunk() {
    let mut chunk = Chunk::default();
    for (layout, index) in [
        (MissedBlocks::BitArray, 0),
        (MissedBlocks::OsmosisBitmap, -1024),
        (MissedBlocks::UpstreamBitmap, -1),
    ] {
        assert!(layout.record_bitmap(&mut chunk, index, 0, true).is_err());
        assert_eq!(chunk, Chunk::default());
    }
}

#[test]
fn downtime_needs_both_strict_thresholds() {
    let window = SigningWindow {
        start_height: 10,
        size: 4,
        min_signed: 2,
    };
    assert_eq!(window.distribution_height(14, 3), None);
    assert_eq!(window.distribution_height(15, 2), None);
    assert_eq!(window.distribution_height(15, 3), Some(13));
}

#[test]
fn follows_go_signed_arithmetic_at_the_boundaries() {
    let layout = MissedBlocks::UpstreamBitmap;
    assert_eq!(layout.record(i64::MAX, false, true).counter, i64::MIN);
    assert_eq!(layout.record(i64::MIN, true, false).counter, i64::MAX);
    let window = SigningWindow {
        start_height: 1,
        size: i64::MAX,
        min_signed: i64::MAX,
    };
    assert_eq!(window.distribution_height(2, 1), Some(0));
    assert_eq!(window.distribution_height(2, 0), None);
}
