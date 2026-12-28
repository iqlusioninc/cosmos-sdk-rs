//! Cancel requests run through the Go staking message servers.

use cosmos_sdk_coins::staking::{
    Cancellation, CancellationError, UnbondingEntry, cancel_unbonding,
};
use cosmos_sdk_math::Int;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn cancellation_matches_go() -> Result {
    let mut cases = 0;
    for line in include_str!("fixtures/cancellation.tsv").lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [count, height, now, amount, expected] = fields.as_slice() else {
            return Err("invalid cancellation fixture".into());
        };
        // The first entry lost three tokens. Two entries at height 10
        // have different deadlines, so neither can be coalesced.
        let mut rows = vec![
            (10, 5, Int::from_i64(10), Int::from_i64(7)),
            (10, 6, Int::from_i64(9), Int::from_i64(9)),
            (12, 0, Int::from_i64(3), Int::from_i64(3)),
        ];
        rows.truncate(count.parse()?);
        let input = rows
            .iter()
            .map(|(height, end, initial, balance)| UnbondingEntry {
                creation_height: *height,
                completion_ns: *end,
                initial_balance: initial,
                balance,
            });
        let result = cancel_unbonding(input, height.parse()?, &Int::parse(amount)?, now.parse()?);
        let got = match result {
            Err(CancellationError::Missing(_)) => "missing".to_owned(),
            Err(CancellationError::Insufficient) => "insufficient".to_owned(),
            Err(CancellationError::Completed) => "completed".to_owned(),
            Err(error) => return Err(error.into()),
            Ok(update) => {
                match update {
                    Cancellation::Remove { index } => {
                        rows.remove(index);
                    }
                    Cancellation::Reduce {
                        index,
                        initial_balance,
                        balance,
                    } => {
                        rows[index].2 = initial_balance;
                        rows[index].3 = balance;
                    }
                }
                if rows.is_empty() {
                    "removed".to_owned()
                } else {
                    rows.iter()
                        .map(|(height, end, initial, balance)| {
                            format!("{height}:{end}:{initial}:{balance}")
                        })
                        .collect::<Vec<_>>()
                        .join(",")
                }
            }
        };
        assert_eq!(got, *expected, "{line}");
        cases += 1;
    }
    assert_eq!(cases, 18);
    Ok(())
}

#[test]
fn invalid_requests_do_not_iterate_entries() {
    let read = std::cell::Cell::new(false);
    let input = || {
        std::iter::from_fn(|| {
            read.set(true);
            None
        })
    };
    for n in [0, -1] {
        assert_eq!(
            cancel_unbonding(input(), 1, &Int::from_i64(n), 0),
            Err(CancellationError::Amount)
        );
        assert_eq!(
            cancel_unbonding(input(), n, &Int::from_i64(1), 0),
            Err(CancellationError::Height)
        );
    }
    assert!(!read.get());
}
