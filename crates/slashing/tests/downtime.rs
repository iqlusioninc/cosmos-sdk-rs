//! Keeper calls and persisted signing records from x/slashing.

use cosmos_sdk_slashing::{DowntimeKeeper, MissedBlocks, SigningInfo, SigningWindow};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use prost::Message;
use prost_types::Timestamp;

struct Trace<'a> {
    failure: &'a str,
    calls: String,
    height: i64,
}

impl DowntimeKeeper for Trace<'_> {
    type Error = &'static str;
    type Timestamp = Timestamp;
    type Validator = i64;

    fn slash(&mut self, height: i64, power: i64) -> Result<i64, Self::Error> {
        self.height = height;
        self.calls.push('S');
        assert_eq!(power, 10);
        if self.failure == "slash" {
            return Err("slash");
        }
        Ok(power)
    }

    fn jail(&mut self, power: i64) -> Result<(), Self::Error> {
        assert_eq!(power, 10);
        self.calls.push('J');
        if self.failure == "jail" {
            return Err("jail");
        }
        Ok(())
    }

    fn jailed_until(&mut self) -> Result<Timestamp, Self::Error> {
        assert_eq!(self.calls, "SJ");
        Ok(Timestamp {
            seconds: 1_700_000_105,
            nanos: 123_456_789,
        })
    }

    fn clear_misses(&mut self) -> Result<(), Self::Error> {
        self.calls.push('C');
        if self.failure == "clear" {
            return Err("clear");
        }
        Ok(())
    }
}

#[test]
fn penalties_match_go() -> Result<(), Box<dyn std::error::Error>> {
    for (sdk, rows, count) in [
        (
            SdkVersion::Celestia(CelestiaSdk::V0_46),
            include_str!("fixtures/downtime-penalty-legacy.tsv"),
            6,
        ),
        (
            SdkVersion::Celestia(CelestiaSdk::V0_52_12),
            include_str!("fixtures/downtime-penalty-celestia.tsv"),
            18,
        ),
        (
            SdkVersion::OsmosisV0_50_14V30,
            include_str!("fixtures/downtime-penalty-osmosis.tsv"),
            18,
        ),
        (
            SdkVersion::UpstreamV0_53_9,
            include_str!("fixtures/downtime-penalty-gaia.tsv"),
            18,
        ),
    ] {
        assert_eq!(rows.lines().count(), count);
        for row in rows.lines() {
            let [vote, failure, before, height, calls, failed, after]: [&str; 7] = row
                .split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| "wrong column count")?;
            let original = hex::decode(before)?;
            let mut info = SigningInfo::<Timestamp>::decode(original.as_slice())?;
            let layout = MissedBlocks::for_sdk(sdk);
            let position = layout
                .position(4, 5, info.start_height, info.index_offset)
                .ok_or("missing vote position")?;
            let update = layout.record(info.missed_blocks_counter, false, vote == "m");
            info.record_vote(position, update);
            let window = SigningWindow {
                start_height: info.start_height,
                size: 4,
                min_signed: 2,
            };
            let mut keeper = Trace {
                failure,
                calls: String::new(),
                height: 0,
            };
            let penalty = window
                .downtime(5, info.missed_blocks_counter, 10)
                .ok_or("missing penalty")?;
            let result = penalty.execute(sdk, &mut keeper, &mut info);
            assert_eq!(
                result.is_err(),
                failed.parse::<bool>()?,
                "{sdk:?} {failure}"
            );
            assert_eq!(keeper.height, height.parse::<i64>()?);
            if result.is_ok() {
                assert_eq!(keeper.calls.pop(), Some('C'));
            }
            assert_eq!(keeper.calls, calls);
            let saved = if result.is_ok() {
                info.encode_to_vec()
            } else {
                original
            };
            assert_eq!(hex::encode(saved), after, "{sdk:?} {failure}");
        }
    }
    Ok(())
}

#[test]
fn local_clear_failures_always_abort_before_resetting_misses() -> Result<(), &'static str> {
    let window = SigningWindow {
        start_height: 0,
        size: 4,
        min_signed: 2,
    };
    assert!(window.downtime(4, 3, 10).is_none());
    assert!(window.downtime(5, 2, 10).is_none());
    let mut info = SigningInfo::<Timestamp> {
        missed_blocks_counter: 3,
        ..Default::default()
    };
    let before = info.clone();
    let mut keeper = Trace {
        failure: "clear",
        calls: String::new(),
        height: 0,
    };
    let penalty = window.downtime(5, 3, 10).ok_or("missing penalty")?;
    assert_eq!(
        penalty.execute(SdkVersion::OsmosisV0_50_14V30, &mut keeper, &mut info),
        Err("clear")
    );
    assert_eq!(keeper.calls, "SJC");
    assert_eq!(info, before);
    Ok(())
}

#[test]
fn legacy_jail_cannot_return_a_recoverable_error() -> Result<(), &'static str> {
    let mut info = SigningInfo::<Timestamp> {
        missed_blocks_counter: 3,
        ..Default::default()
    };
    let before = info.clone();
    let mut keeper = Trace {
        failure: "jail",
        calls: String::new(),
        height: 0,
    };
    let penalty = SigningWindow {
        start_height: 0,
        size: 4,
        min_signed: 2,
    }
    .downtime(5, 3, 10)
    .ok_or("missing penalty")?;
    let sdk = SdkVersion::Celestia(CelestiaSdk::V0_46);
    assert_eq!(penalty.execute(sdk, &mut keeper, &mut info), Err("jail"));
    assert_eq!(keeper.calls, "SJ");
    assert_eq!(info, before);
    Ok(())
}
