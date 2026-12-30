//! Match x/bank integer coin construction and arithmetic, including the SDK's order of checks.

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

#[test]
fn safe_sub_matches_go_on_normalized_payments() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_coins::integer::subtract;
    let input = include_str!("fixtures/subtract.tsv");
    assert_eq!(input.lines().count(), 16);
    for line in input.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [first, second, expected] = fields.as_slice() else {
            return Err("bad fixture".into());
        };
        let left = coins(first)?;
        let right = coins(second)?;
        let result = subtract(left.iter().map(view), right.iter().map(view), |d, n| (d, n));
        let actual = match result {
            Ok(entries) => {
                let negative = entries.iter().any(|(_, n)| n.is_negative());
                let text = entries
                    .into_iter()
                    .map(|(d, n)| format!("{d}={n}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                format!("{negative} {}", if text.is_empty() { "-" } else { &text })
            }
            Err(error) => format!("panic {error}"),
        };
        assert_eq!(actual, *expected, "{first} - {second}");
    }
    Ok(())
}

fn view((denom, amount): &(String, Int)) -> (&str, &Int) {
    (denom, amount)
}

#[test]
fn new_coins_uses_the_selected_denomination_rules() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_coins::integer::{new_coins, safe_sub};
    use cosmos_sdk_version::SdkVersion;
    for &sdk in SdkVersion::SUPPORTED {
        let input = match sdk {
            SdkVersion::OsmosisV0_50_14V30 => include_str!("fixtures/new-osmosis.tsv"),
            _ => include_str!("fixtures/new.tsv"),
        };
        assert_eq!(input.lines().count(), 32);
        for line in input.lines() {
            let mut fields = line.split('\t');
            let raw = fields.next().ok_or("payment")?;
            let expected = fields.next().ok_or("new coins")?;
            let expected_diff = fields.next().ok_or("difference")?;
            let result = new_coins(sdk, coins(raw)?, view);
            let actual = match result {
                Ok(entries) if entries.is_empty() => "-".to_owned(),
                Ok(entries) => entries
                    .into_iter()
                    .map(|(d, n)| format!("{d}={n}"))
                    .collect::<Vec<_>>()
                    .join(" "),
                Err(error) => format!("panic {error}"),
            };
            assert_eq!(format!("{actual:?}"), expected, "{sdk:?} {raw}");
            let balance = coins("aaa=1 aaa=3 bbb=3 ccc=1")?;
            let payment = coins(raw)?;
            let diff = safe_sub(sdk, &balance, &payment, view, |d, n| (d, n));
            let actual = match diff {
                Ok((entries, negative)) => {
                    let text = entries
                        .into_iter()
                        .map(|(d, n)| format!("{d}={n}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!("{negative} {}", if text.is_empty() { "-" } else { &text })
                }
                Err(error) => format!("panic {error}"),
            };
            assert_eq!(
                format!("{actual:?}"),
                expected_diff,
                "{sdk:?} balance - {raw}"
            );
        }
    }
    Ok(())
}

#[test]
fn comparisons_match_go_including_empty_and_raw_lists() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_coins::integer::{
        denoms_subset_of, is_all_gt, is_all_gte, is_any_gt, is_any_gte,
    };
    fn parts(coin: &(String, Int)) -> (&str, &Int) {
        (&coin.0, &coin.1)
    }
    let input = include_str!("fixtures/compare.tsv");
    assert_eq!(input.lines().count(), 256);
    for line in input.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [first, second, expected] = fields.as_slice() else {
            return Err("bad comparison fixture".into());
        };
        let a = coins(first)?;
        let b = coins(second)?;
        let actual = [
            denoms_subset_of(&a, &b, parts),
            is_all_gt(&a, &b, parts),
            is_all_gte(&a, &b, parts),
            is_any_gt(&a, &b, parts),
            is_any_gte(&a, &b, parts),
        ];
        assert_eq!(
            actual.map(|v| v.to_string()).join(" "),
            *expected,
            "{first:?} vs {second:?}"
        );
    }
    Ok(())
}
