//! Multidenomination delegation tracking across all supported SDKs.
use cosmos_sdk_coins::vesting::{Delegated, DelegatedCoins, TrackingError};
use cosmos_sdk_math::Int;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn coins(raw: &str) -> Result<Vec<(String, Int)>> {
    raw.split(',')
        .filter(|part| !part.is_empty())
        .map(|coin| {
            let n = coin
                .find(|ch: char| !ch.is_ascii_digit())
                .ok_or("missing coin denom")?;
            let (value, denom) = coin.split_at(n);
            Ok((denom.to_owned(), Int::parse(value)?))
        })
        .collect()
}

#[test]
fn ordered_refunds_match_go() -> Result {
    let mut count = 0;
    for row in include_str!("fixtures/refunds.tsv").lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [
            vesting,
            free,
            refund,
            expected_vesting,
            expected_free,
            expected_count,
        ] = fields.as_slice()
        else {
            return Err("invalid refund vector".into());
        };
        let requested = coins(refund)?;
        let next = DelegatedCoins::track(
            coins(vesting)?,
            coins(free)?,
            requested
                .iter()
                .map(|(denom, amount)| (denom.as_str(), amount)),
            Delegated::undelegate,
        )?;
        let (vested, available) = next.into_coins(|denom, value| format!("{value}{denom}"));
        assert_eq!(
            vested.len() + available.len(),
            expected_count.parse::<usize>()?,
            "{row}"
        );
        assert_eq!(vested.join(","), *expected_vesting, "{row}");
        assert_eq!(available.join(","), *expected_free, "{row}");
        count += 1;
    }
    assert_eq!(count, 5);
    Ok(())
}

#[test]
fn delegation_checks_each_denom_against_prior_changes() -> Result {
    let track = |limit: u64| {
        DelegatedCoins::track(
            [],
            [],
            [("uosmo", 3), ("atom", 2), ("uosmo", 5)],
            |current, amount| {
                current.delegate(
                    &Int::from_u64(limit),
                    &Int::from_u64(6),
                    &Int::from_u64(amount),
                )
            },
        )
    };
    assert!(matches!(track(4), Err(TrackingError::InvalidDelegation)));
    let (vesting, free) = track(8)?.into_coins(|denom, value| format!("{value}{denom}"));
    assert_eq!(vesting, ["2atom", "6uosmo"]);
    assert_eq!(free, ["2uosmo"]);
    Ok(())
}
