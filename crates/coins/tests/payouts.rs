//! Cross-check allocation, withdrawal and hook writes from the Go keepers.
use cosmos_sdk_coins::distribution::{Payment, Settlement, Trigger, split_commission, withdrawal};
use cosmos_sdk_coins::{DecCoin, safe_sub};
use cosmos_sdk_math::LegacyDec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn coins(amount: &str) -> Result<Vec<DecCoin>> {
    Ok(vec![DecCoin::new("uatom", LegacyDec::from_str_go(amount)?)])
}

fn display<T: ToString>(coins: &[T]) -> String {
    if coins.is_empty() {
        return "-".to_owned();
    }
    coins
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn compare(sdk: SdkVersion, row: &[&str]) -> Result<()> {
    let (sent, trace) = match sdk {
        SdkVersion::Celestia(CelestiaSdk::V0_46) | SdkVersion::OsmosisV0_50_14V30 => (7, 10),
        SdkVersion::Celestia(_) => (11, 12),
        SdkVersion::UpstreamV0_53_9 => (13, 14),
    };
    let tokens = coins(row[0])?;
    let split =
        split_commission(&tokens, &LegacyDec::from_str_go(row[1])?)?.ok_or("invalid commission")?;
    assert_eq!(display(&split.commission), row[4]);
    assert_eq!(display(&split.shared), row[5]);
    let total = if row[2] == "-" {
        tokens
    } else {
        coins(row[2])?
    };
    let trigger = if row[3].parse()? {
        Trigger::BeforeSharesChange
    } else {
        Trigger::Explicit
    };
    let plan = withdrawal(sdk, trigger, &split.shared, &total, |denom, amount| {
        format!("{amount}{denom}")
    })?;
    let mut writes = Vec::new();
    let bank = match plan.payment {
        Payment::None => {
            assert_eq!(plan.whole, Vec::<String>::new());
            "-".to_owned()
        }
        Payment::Direct => display(&plan.whole),
        Payment::Accrue => {
            writes.push("set0a");
            "-".to_owned()
        }
        Payment::WithAccrued => {
            writes.push("del0a");
            display(&plan.whole)
        }
    };
    assert_eq!(bank, row[sent], "{sdk:?} {row:?}");
    let paid = match trigger {
        Trigger::BeforeSharesChange => "-".to_owned(),
        Trigger::Explicit if plan.whole.is_empty() => "0uatom".to_owned(),
        Trigger::Explicit => display(&plan.whole),
    };
    assert_eq!(paid, row[6]);
    let mut pool = "-".to_owned();
    plan.settle(|change| -> Result<()> {
        match change {
            Settlement::Debit(amount) => {
                let (left, negative) = safe_sub(&total, &amount)?;
                assert!(!negative);
                assert_eq!(display(&left), row[8]);
                writes.push("set02");
            }
            Settlement::CommunityPool(remainder) => {
                pool = display(&remainder);
                writes.push("set00");
            }
        }
        Ok(())
    })?;
    assert_eq!(pool, row[9]);
    let expected = row[trace]
        .split(',')
        .filter(|k| matches!(*k, "set0a" | "del0a" | "set00" | "set02"))
        .collect::<Vec<_>>();
    assert_eq!(writes, expected, "{sdk:?} {row:?}");
    Ok(())
}

#[test]
fn go_delegation_payouts_and_hook_writes() -> Result<()> {
    let mut compared = 0;
    for line in include_str!("fixtures/payouts.tsv").lines() {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 15);
        for &sdk in SdkVersion::SUPPORTED {
            compare(sdk, &row)?;
            compared += 1;
        }
    }
    assert_eq!(compared, 12 * SdkVersion::SUPPORTED.len());
    Ok(())
}

#[test]
fn sparse_rewards_cap_per_denom_and_stop_on_write_error() -> Result<()> {
    let earned = [
        DecCoin::new("abc", LegacyDec::new(3)),
        DecCoin::new("def", LegacyDec::new(2)),
        DecCoin::new("xyz", LegacyDec::new(4)),
    ];
    let total = [
        DecCoin::new("abc", LegacyDec::from_str_go("1.5")?),
        DecCoin::new("xyz", LegacyDec::new(6)),
    ];
    for &sdk in SdkVersion::SUPPORTED {
        let plan = withdrawal(sdk, Trigger::Explicit, &earned, &total, |denom, amount| {
            format!("{amount}{denom}")
        })?;
        assert_eq!(plan.whole, ["1abc", "4xyz"]);
        assert_eq!(display(&plan.remainder), "0.500000000000000000abc");
        let mut calls = 0;
        let result = plan.settle(|_| {
            calls += 1;
            Err("keeper")
        });
        assert_eq!(result, Err("keeper"));
        assert_eq!(calls, 1);
    }
    assert!(split_commission(&earned, &LegacyDec::new(2))?.is_none());
    Ok(())
}

#[test]
fn redirected_gaia_payment_credits_whole_coins_before_the_debit() -> Result<()> {
    let tokens = coins("2")?;
    let mut plan = withdrawal(
        SdkVersion::UpstreamV0_53_9,
        Trigger::Explicit,
        &tokens,
        &tokens,
        |_, amount| amount,
    )?;
    plan.remainder = tokens.clone();
    let mut writes = Vec::new();
    plan.settle(|change| -> Result<()> {
        match change {
            Settlement::CommunityPool(credit) => {
                assert_eq!(credit, tokens);
                writes.push("pool");
            }
            Settlement::Debit(debit) => {
                assert_eq!(debit, tokens);
                writes.push("outstanding");
            }
        }
        Ok(())
    })?;
    assert_eq!(writes, ["pool", "outstanding"]);
    Ok(())
}
