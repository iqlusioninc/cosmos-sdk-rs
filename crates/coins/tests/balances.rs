//! Every denomination in the Go account and bank getters.
use cosmos_sdk_coins::vesting::{BalanceError, Schedule, locked, unvested};
use cosmos_sdk_math::Int;

type Coins = Vec<(String, Int)>;

fn funds(list: &[(&str, u64)]) -> Coins {
    list.iter()
        .map(|(d, a)| ((*d).to_owned(), Int::from_u64(*a)))
        .collect()
}

fn text(coins: &[(String, Int)]) -> String {
    if coins.is_empty() {
        return "-".into();
    }
    coins
        .iter()
        .map(|(d, a)| format!("{a}{d}"))
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn all_vesting_balances_match_go() -> Result<(), Box<dyn std::error::Error>> {
    let periods = [
        (1, funds(&[("aaa", 1), ("ccc", 1)])),
        (3, funds(&[("bbb", 9), ("ccc", 2)])),
        (2, funds(&[("ccc", 1)])),
        (4, funds(&[("bbb", 8), ("ccc", 5)])),
        (2, funds(&[("ccc", 1)])),
    ];
    let original = funds(&[("aaa", 1), ("bbb", 17), ("ccc", 10)]);
    let delegated = funds(&[("aaa", 1), ("bbb", 5), ("ddd", 3)]);
    let rows = include_str!("fixtures/vesting-balances.tsv");
    assert_eq!(rows.lines().count(), 60);
    for line in rows.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [kind, seconds, vested, remaining, held] = fields.as_slice() else {
            return Err("malformed fixture".into());
        };
        let schedule = match *kind {
            "continuous" => Schedule::Continuous {
                start: 100,
                end: 112,
            },
            "delayed" => Schedule::Delayed { end: 112 },
            "periodic" => Schedule::Periodic {
                start: 100,
                end: 112,
            },
            "permanent" => Schedule::Permanent,
            _ => return Err("unknown schedule".into()),
        };
        let now = seconds.parse()?;
        let release = schedule.vested(
            now,
            &original,
            &periods,
            |p| p.0,
            |p| Ok::<_, std::convert::Infallible>(p.1.clone()),
        )?;
        assert_eq!(text(&release), *vested, "{line}");
        let unvested = unvested(&original, release)?;
        assert_eq!(text(&unvested), *remaining, "{line}");
        let locked = locked(unvested, &delegated)?;
        assert_eq!(text(&locked), *held, "{line}");
    }
    Ok(())
}

#[test]
fn period_decoding_stops_at_the_first_unreleased_period_or_error() {
    let schedule = Schedule::Periodic { start: 10, end: 15 };
    let original = funds(&[("aaa", 2)]);
    let periods = [1, 2, 2];
    let read = |now| {
        schedule.vested(
            now,
            &original,
            &periods,
            |n| *n,
            |n| {
                if *n == 1 {
                    Ok(funds(&[("aaa", 1)]))
                } else {
                    Err("amount")
                }
            },
        )
    };
    assert_eq!(read(10), Ok(vec![]));
    assert_eq!(read(11), Ok(funds(&[("aaa", 1)])));
    assert_eq!(read(13), Err(BalanceError::Period("amount")));
    assert_eq!(read(15), Ok(original.clone()));
}

#[test]
fn vesting_amount_errors_precede_later_payments() -> Result<(), cosmos_sdk_math::MathError> {
    let schedule = Schedule::Periodic { start: 10, end: 15 };
    let max = Int::unmarshal(
        b"115792089237316195423570985008687907853269984665640564039457584007913129639935",
    )?;
    let periods = [
        Ok(vec![("aaa".into(), max)]),
        Ok(funds(&[("aaa", 1)])),
        Err("later"),
    ];
    let err = schedule.vested(14, &[], &periods, |_| 1, Clone::clone);
    assert!(matches!(err, Err(BalanceError::Arithmetic(_))));
    let unsorted = funds(&[("bbb", 2), ("aaa", 1)]);
    assert_eq!(
        schedule.vested(
            11,
            &[],
            std::slice::from_ref(&unsorted),
            |_| 1,
            |p| Ok::<_, ()>(p.clone())
        ),
        Err(BalanceError::PeriodOrder)
    );
    assert_eq!(
        unvested(&unsorted, vec![]),
        Err(BalanceError::OriginalOrder)
    );
    assert_eq!(
        unvested(&funds(&[("aaa", 1)]), funds(&[("aaa", 2)])),
        Err(BalanceError::Negative)
    );
    Ok(())
}
