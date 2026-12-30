//! Match x/bank integer coin addition, including the SDK's order of checks.

use cosmos_sdk_coins::integer::add;
use cosmos_sdk_math::Int;

type Coins = Vec<(String, Int)>;

fn coins(raw: &str) -> Result<Coins, Box<dyn std::error::Error>> {
    raw.split_ascii_whitespace()
        .map(|pair| {
            let (denom, value) = pair.split_once('=').ok_or("coin")?;
            Ok((denom.to_owned(), Int::parse(value)?))
        })
        .collect()
}

#[test]
fn add_matches_the_go_sdk_on_raw_lists() -> Result<(), Box<dyn std::error::Error>> {
    let input = include_str!("fixtures/add.tsv");
    assert_eq!(input.lines().count(), 24);
    for line in input.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [first, second, expected] = fields.as_slice() else {
            return Err("bad fixture".into());
        };
        let left = coins(first)?;
        let right = coins(second)?;
        let result = add(&left, &right, |c| (&c.0, &c.1), |d, n| (d, n));
        let actual = match result {
            Ok(v) if v.is_empty() => "-".to_owned(),
            Ok(v) => v
                .iter()
                .map(|(d, n)| format!("{d}={n}"))
                .collect::<Vec<_>>()
                .join(" "),
            Err(e) => format!("panic {e}"),
        };
        assert_eq!(actual, *expected, "{first} + {second}");
    }
    Ok(())
}

#[test]
fn a_long_run_of_duplicates_is_consumed_once() -> Result<(), Box<dyn std::error::Error>> {
    let left = vec![("uatom".to_owned(), Int::from_i64(1)); 8_192];
    let right = vec![("uatom".to_owned(), Int::from_i64(-1)); 8_191];
    let visits = std::cell::Cell::new(0);
    let sum = add(
        &left,
        &right,
        |coin| {
            visits.set(visits.get() + 1);
            (&coin.0, &coin.1)
        },
        |denom, amount| (denom, amount),
    )?;
    assert_eq!(sum, coins("uatom=1")?);
    // Two reads per adjacent pair for ordering, then one per coin.
    assert!(visits.get() <= 3 * (left.len() + right.len()));
    Ok(())
}
