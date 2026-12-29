//! Match the signing record written by the SDK slashing hook.
use cosmos_sdk_slashing::{MissedBlocks, SigningInfo};
use prost::Message;
use prost_types::Timestamp;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn decode(raw: &str) -> Result<Vec<u8>> {
    assert!(raw.is_ascii());
    assert_eq!(raw.len() % 2, 0);
    Ok((0..raw.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&raw[i..i + 2], 16))
        .collect::<std::result::Result<_, _>>()?)
}

#[test]
fn bond_matches_go_including_previous_jail_and_vote_state() -> Result<()> {
    let mut count = 0;
    for row in include_str!("fixtures/signing-info.tsv").lines() {
        let mut cols = row.split('\t');
        let height = cols.next().ok_or("height")?.parse()?;
        let address = cols.next().ok_or("address")?;
        let prior = decode(cols.next().ok_or("previous record")?)?;
        let expected = decode(cols.next().ok_or("expected record")?)?;
        assert!(cols.next().is_none());
        let previous = (!prior.is_empty())
            .then(|| SigningInfo::decode(&prior[..]))
            .transpose()?;
        let next = SigningInfo::after_bond(previous, height, Timestamp::default(), || {
            if !prior.is_empty() {
                return Err("existing address must stay as stored");
            }
            Ok(address.to_owned())
        })?;
        assert_eq!(next.encode_to_vec(), expected);
        count += 1;
    }
    assert_eq!(count, 16);
    Ok(())
}

#[test]
fn first_bond_requires_a_consensus_address() {
    let result = SigningInfo::after_bond(None, 5, Timestamp::default(), || Err("no address"));
    assert_eq!(result, Err("no address"));
}

#[test]
fn vote_and_reset_preserve_start_height_and_jail_fields() -> Result<()> {
    let info = SigningInfo {
        address: "validator".into(),
        start_height: 111,
        index_offset: 7,
        jailed_until: Timestamp {
            seconds: 50,
            nanos: 300,
        },
        tombstoned: false,
        missed_blocks_counter: 2,
    };
    for layout in [
        MissedBlocks::BitArray,
        MissedBlocks::CelestiaBitmap,
        MissedBlocks::UpstreamBitmap,
        MissedBlocks::OsmosisBitmap,
    ] {
        let mut state = info.clone();
        let position = layout
            .position(100, 130, state.start_height, state.index_offset)
            .ok_or("invalid vote")?;
        let update = layout.record(state.missed_blocks_counter, false, true);
        state.record_vote(position, update);
        assert_eq!(
            state.index_offset,
            if layout == MissedBlocks::OsmosisBitmap {
                7
            } else {
                8
            }
        );
        assert_eq!(state.missed_blocks_counter, 3);
        state.reset_misses();
        assert_eq!(
            state,
            SigningInfo {
                index_offset: 0,
                missed_blocks_counter: 0,
                ..info.clone()
            }
        );
    }
    Ok(())
}
