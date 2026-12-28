//! Check both delay dimensions against ibc-go's recorded store reads.
use cosmos_sdk_ibc::Height;
use cosmos_sdk_ibc::tendermint::{Delay, DelayError};

#[test]
fn delay_traces_match_both_client_entry_points() -> Result<(), Box<dyn std::error::Error>> {
    let cases = include_str!("delays.tsv");
    assert_eq!(cases.lines().count(), 21);
    for line in cases.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [
            time,
            blocks,
            has_time,
            has_height,
            processed,
            revision,
            height,
            expected_reads,
            outcome,
        ] = fields.as_slice()
        else {
            return Err(format!("invalid delay case {line}").into());
        };
        let delay = Delay {
            time_nanos: time.parse()?,
            blocks: blocks.parse()?,
        };
        let saved_time = has_time.parse::<bool>()?.then_some(processed.parse()?);
        let saved_height = has_height
            .parse::<bool>()?
            .then_some(Height::new(revision.parse()?, height.parse()?));
        let mut reads = String::new();
        let result = delay.verify(
            &mut reads,
            555,
            |s| {
                s.push('t');
                Ok::<_, ()>(saved_time)
            },
            |s| {
                s.push('h');
                Ok(saved_height)
            },
            |_| Ok(Height::new(9, 64)),
        );
        assert_eq!(reads, *expected_reads, "{line}");
        let observed = match result {
            Ok(()) => "ready",
            Err(DelayError::MissingTime) => "missing-time",
            Err(DelayError::MissingHeight) => "missing-height",
            Err(DelayError::Time { current, required }) => {
                assert_eq!(current, 555);
                assert!(required > current);
                "time"
            }
            Err(DelayError::Height { current, required }) => {
                assert_eq!(current, Height::new(9, 64));
                assert!(required > current);
                "height"
            }
            Err(DelayError::Source(())) => return Err("unexpected read error".into()),
        };
        assert_eq!(observed, *outcome, "{line}");
    }
    Ok(())
}

#[test]
fn read_failures_stop_at_the_first_required_operation() {
    let delay = Delay::from_connection(7, 4);
    let mut calls = Vec::new();
    for fail in 1..=3 {
        calls.clear();
        let result = delay.verify(
            &mut calls,
            100,
            |s| {
                s.push(1);
                if fail == 1 { Err(1) } else { Ok(Some(90)) }
            },
            |s| {
                s.push(2);
                if fail == 2 {
                    Err(2)
                } else {
                    Ok(Some(Height::new(1, 90)))
                }
            },
            |s| {
                s.push(3);
                Err(3)
            },
        );
        assert_eq!(result, Err(DelayError::Source(fail)));
        assert_eq!(calls, (1..=fail).collect::<Vec<_>>());
    }
}

#[test]
fn block_delay_keeps_the_ibc_go_float_rounding() -> Result<(), Box<dyn std::error::Error>> {
    let cases = include_str!("blocks-amd64.tsv");
    assert_eq!(cases.lines().count(), 16);
    for line in cases.lines() {
        let fields = line
            .split('\t')
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()?;
        let &[time_nanos, expected, blocks] = fields.as_slice() else {
            return Err(format!("invalid delay inputs {line}").into());
        };
        assert_eq!(
            Delay::from_connection(time_nanos, expected),
            Delay { time_nanos, blocks }
        );
    }
    Ok(())
}
