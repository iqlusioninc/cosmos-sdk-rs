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

// The keeper stops at the first jail. Compare both the distribution
// height supplied to staking and the signing bytes persisted by slashing.
#[test]
fn downtime_matches_go_signing_record() -> Result<()> {
    use cosmos_sdk_slashing::SigningWindow;

    let standard = include_str!("fixtures/downtime.tsv");
    for (layout, rows) in [
        (MissedBlocks::BitArray, standard),
        (MissedBlocks::CelestiaBitmap, standard),
        (MissedBlocks::UpstreamBitmap, standard),
        (
            MissedBlocks::OsmosisBitmap,
            include_str!("fixtures/downtime-osmosis.tsv"),
        ),
    ] {
        let mut count = 0;
        for line in rows.lines() {
            let [votes, prior, distributed, expected] = line.split('\t').collect::<Vec<_>>()[..]
            else {
                return Err("invalid slashing record".into());
            };
            let mut info = SigningInfo::<Timestamp>::decode(decode(prior)?.as_slice())?;
            let window = SigningWindow {
                start_height: info.start_height,
                size: 4,
                min_signed: 2,
            };
            let mut missed = [false; 4];
            let mut penalty = None;
            for (n, vote) in votes.bytes().enumerate() {
                let height = 5 + i64::try_from(n)?;
                let pos = layout
                    .position(window.size, height, info.start_height, info.index_offset)
                    .ok_or("invalid window")?;
                let bit = &mut missed[usize::try_from(pos.index)?];
                let update = layout.record(info.missed_blocks_counter, *bit, vote == b'm');
                *bit = vote == b'm';
                info.record_vote(pos, update);
                penalty = window.distribution_height(height, update.counter);
                if penalty.is_some() {
                    let until = Timestamp {
                        seconds: 1_700_000_100 + height,
                        nanos: 123_456_789,
                    };
                    info.after_downtime(layout, until);
                    break;
                }
            }
            assert_eq!(penalty.unwrap_or(0), distributed.parse::<i64>()?);
            assert_eq!(
                info.encode_to_vec(),
                decode(expected)?,
                "{layout:?} {votes} {}",
                info.index_offset
            );
            count += 1;
        }
        assert_eq!(count, 24);
    }
    Ok(())
}
