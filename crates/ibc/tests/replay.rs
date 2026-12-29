//! ibc-go v8 and v10 invoke the same replay check during receipt and `ReCheckTx`.

use cosmos_sdk_ibc::replay::{self, Action, Order, ReceiveError};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn pinned_channel_keepers_agree_on_receipt_bytes_and_sequences() -> Result<()> {
    let fixtures = include_str!("replay.tsv");
    assert_eq!(fixtures.lines().count(), 17);
    for row in fixtures.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [
            order,
            seq,
            start,
            next,
            seen,
            code,
            events,
            start_key,
            next_key,
            next_hex,
            receipt,
            receipt_hex,
        ] = fields.as_slice()
        else {
            return Err("malformed replay vector".into());
        };
        let order = Order::from(order.parse::<i32>()?);
        let seq: u64 = seq.parse()?;
        let start: u64 = start.parse()?;
        let next: u64 = next.parse()?;
        let mut state = BTreeMap::<Vec<u8>, Vec<u8>>::new();
        for (key, n) in [(start_key, start), (next_key, next)] {
            if n != 0 {
                state.insert(key.as_bytes().to_vec(), n.to_be_bytes().to_vec());
            }
        }
        if seen.parse::<bool>()? {
            state.insert(receipt.as_bytes().to_vec(), vec![1]);
        }
        let mut reads = vec![];
        let action = replay::check_packet("transfer", "channel-71", seq, order, |key| {
            reads.push(key.to_vec());
            Ok::<_, std::convert::Infallible>(state.get(key).cloned())
        });
        let mut expected = vec![start_key.as_bytes()];
        if seq >= start {
            match order {
                Order::Unordered => expected.push(receipt.as_bytes()),
                Order::Ordered => expected.push(next_key.as_bytes()),
                Order::Unspecified => {}
            }
        }
        assert_eq!(reads, expected, "{row}");
        let (actual, duplicate_events) = match action {
            Ok(Action::Write { key, value }) => {
                assert!(key == next_key.as_bytes() || key == receipt.as_bytes());
                state.insert(key, value);
                (0, 0)
            }
            Ok(Action::Untracked) => (0, 0),
            Ok(Action::Duplicate) => (23, 1),
            Err(ReceiveError::PreviousUpgrade) => (19, 0),
            Err(ReceiveError::MissingSequence) => (11, 0),
            Err(ReceiveError::OutOfOrder { expected }) => {
                assert_eq!(expected, next);
                (21, 0)
            }
            Err(ReceiveError::Read(never)) => match never {},
            Err(ReceiveError::TruncatedSequence) => return Err("truncated keeper counter".into()),
        };
        assert_eq!(actual, code.parse::<u32>()?, "{row}");
        assert_eq!(duplicate_events, events.parse::<u32>()?, "{row}");
        for (key, want) in [(next_key, next_hex), (receipt, receipt_hex)] {
            let bytes = state.get(key.as_bytes()).map_or(&[][..], Vec::as_slice);
            assert_eq!(format!("0x{}", hex::encode(bytes)), **want, "{row}");
        }
    }
    Ok(())
}

#[test]
fn a_read_failure_never_produces_a_receipt() {
    for order in [Order::Ordered, Order::Unordered] {
        for failure in 1..=2 {
            let mut reads = 0;
            let result = replay::check_packet("transfer", "channel-0", 1, order, |_| {
                reads += 1;
                if failure == reads {
                    Err(reads)
                } else {
                    Ok(None)
                }
            });
            assert_eq!(result, Err(ReceiveError::Read(failure)));
            assert_eq!(reads, failure);
        }
    }
}

#[test]
fn a_short_counter_does_not_admit_the_packet() {
    for fail_at in 1..=2 {
        let mut reads = 0;
        let result = replay::check_packet("transfer", "channel-0", 1, Order::Ordered, |_| {
            reads += 1;
            Ok::<_, ()>((fail_at == reads).then(|| vec![1; 7]))
        });
        assert_eq!(result, Err(ReceiveError::TruncatedSequence));
        assert_eq!(reads, fail_at);
    }
}
