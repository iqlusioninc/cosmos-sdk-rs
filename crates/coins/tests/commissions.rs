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

#[test]
fn validator_removal_matches_the_go_staking_hooks() -> Result<()> {
    use cosmos_sdk_coins::add;
    use cosmos_sdk_coins::distribution::{RemovalStep, validator_removal};
    use cosmos_sdk_version::SdkVersion;
    let cases = include_str!("fixtures/removals.tsv");
    assert_eq!(cases.lines().count(), 20);
    let address = [1, 42];
    for &sdk in SdkVersion::SUPPORTED {
        for line in cases.lines() {
            let row: Vec<_> = line.split('\t').collect();
            assert_eq!(row.len(), 9);
            let earned = parse(row[0])?;
            let outstanding = parse(row[1])?;
            let blocked: bool = row[2].parse()?;
            let plan = validator_removal(sdk, &outstanding, &earned, |d, n| (d.to_owned(), n))?
                .ok_or("negative rewards")?;
            let mut pool = Vec::new();
            let mut sent = "-".to_owned();
            let mut writes = Vec::new();
            plan.settle(&address, |step| -> Result<()> {
                match step {
                    RemovalStep::CommunityPool(coins) => {
                        pool = add(&pool, &coins)?;
                        writes.push("set00".to_owned());
                    }
                    RemovalStep::Withdraw { whole, remainder } => {
                        let change = if sdk == SdkVersion::UpstreamV0_53_9 && blocked {
                            earned.clone()
                        } else {
                            if !whole.is_empty() {
                                sent = integers(&whole);
                                writes.push("send".to_owned());
                            }
                            remainder
                        };
                        if !change.is_empty() {
                            pool = add(&pool, &change)?;
                            writes.push("set00".to_owned());
                        }
                    }
                    RemovalStep::Delete(key) => {
                        assert!(matches!(key[0], 2 | 6 | 7));
                        assert_eq!(key[1..], address);
                        writes.push(format!("del{:02x}", key[0]));
                    }
                    RemovalStep::DeletePrefix(key) => {
                        assert!(matches!(key[0], 5 | 8));
                        assert_eq!(key[1..], address);
                        writes.push(format!("del{:02x}", key[0]));
                    }
                }
                Ok(())
            })?;
            let col = if sdk == SdkVersion::UpstreamV0_53_9 {
                6
            } else {
                3
            };
            assert_eq!(sent, row[col], "{sdk:?} {line}");
            assert_eq!(
                field(pool.iter().map(ToString::to_string)),
                row[col + 1],
                "{sdk:?} {line}"
            );
            assert_eq!(writes.join(","), row[col + 2], "{sdk:?} {line}");
        }
    }
    Ok(())
}

#[test]
fn validator_removal_stops_before_cleanup_on_failure() -> Result<()> {
    use cosmos_sdk_coins::distribution::{RemovalStep, validator_removal};
    use cosmos_sdk_version::SdkVersion;
    let earned = parse("1.25uatom")?;
    for &sdk in SdkVersion::SUPPORTED {
        assert!(validator_removal(sdk, &[], &earned, |_, n| n)?.is_none());
        let plan = validator_removal(sdk, &earned, &earned, |_, n| n)?.ok_or("missing plan")?;
        let mut deleted = false;
        let result = plan.settle(&[1, 42], |step| match step {
            RemovalStep::CommunityPool(_) => Ok(()),
            RemovalStep::Withdraw { .. } => Err("send"),
            _ => {
                deleted = true;
                Ok(())
            }
        });
        assert_eq!(result, Err("send"));
        assert!(!deleted);
    }
    Ok(())
}
