//! Compare the public validator commission keeper in all ten SDK releases.

use cosmos_sdk_coins::distribution::{CommissionStep, validator_commission};
use cosmos_sdk_coins::{DecCoin, safe_sub};
use cosmos_sdk_math::{Int, LegacyDec};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Coins = Vec<(String, Int)>;

fn parse(text: &str) -> Result<Vec<DecCoin>> {
    if text == "-" {
        return Ok(Vec::new());
    }
    text.split(',')
        .map(|coin| {
            let index = coin.find('u').ok_or("denom")?;
            let (n, denom) = coin.split_at(index);
            Ok(DecCoin::new(denom, LegacyDec::from_str_go(n)?))
        })
        .collect()
}

fn field(values: impl Iterator<Item = String>) -> String {
    let text = values.collect::<Vec<_>>().join(",");
    if text.is_empty() {
        "-".to_owned()
    } else {
        text
    }
}

fn integers(values: &Coins) -> String {
    field(values.iter().map(|(denom, n)| format!("{n}{denom}")))
}

#[test]
fn validator_commission_matches_all_go_keepers() -> Result<()> {
    let cases = include_str!("fixtures/commissions.tsv");
    assert_eq!(cases.lines().count(), 10);
    for line in cases.lines() {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 8);
        let earned = parse(row[0])?;
        let mut left = parse(row[1])?;
        let mut kept = Vec::new();
        let mut sent = "-".to_owned();
        let mut writes = Vec::new();
        let plan = validator_commission(&earned, |denom, amount| (denom.to_owned(), amount))?;
        let (status, paid) = if let Some(plan) = plan {
            let paid = plan.settle(std::convert::identity, |op| -> Result<()> {
                match op {
                    CommissionStep::Retain(fraction) => {
                        writes.push("set07");
                        kept = fraction;
                    }
                    CommissionStep::Debit(amount) => {
                        writes.push("set02");
                        let debit: Vec<_> = amount
                            .iter()
                            .map(|(denom, n)| DecCoin::new(denom, LegacyDec::from_int(n)))
                            .collect();
                        let (next, negative) = safe_sub(&left, &debit)?;
                        assert!(!negative);
                        left = next;
                    }
                    CommissionStep::Pay(amount) => {
                        writes.push("send");
                        sent = integers(amount);
                    }
                }
                Ok(())
            })?;
            ("ok", integers(&paid))
        } else {
            ("empty", "-".to_owned())
        };
        assert_eq!(status, row[2]);
        assert_eq!(paid, row[3]);
        assert_eq!(sent, row[4]);
        assert_eq!(field(kept.iter().map(ToString::to_string)), row[5]);
        assert_eq!(field(left.iter().map(ToString::to_string)), row[6]);
        assert_eq!(field(writes.iter().map(ToString::to_string)), row[7]);
    }
    Ok(())
}

#[test]
fn a_failed_accounting_write_stops_before_payout() -> Result<()> {
    let earned = parse("1.25uatom")?;
    for stop in 1..=3 {
        let plan = validator_commission(&earned, |_, amount| amount)?.ok_or("no plan")?;
        let mut calls = 0;
        let result = plan.settle(std::convert::identity, |_| {
            calls += 1;
            if calls == stop {
                Err("write failed")
            } else {
                Ok(())
            }
        });
        assert_eq!(result, Err("write failed"));
        assert_eq!(calls, stop);
    }
    Ok(())
}
