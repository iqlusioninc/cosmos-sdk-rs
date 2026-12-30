//! Public Go `MsgSubmitProposal` and `MsgDeposit` results for each SDK release.

use cosmos_sdk_coins::governance::{
    DepositRule, deposit_denoms_allowed, deposit_shortfall, is_all_gte,
};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{SdkVersion, StoreLayout};
use std::{collections::BTreeMap, error::Error};

type Coins<'a> = BTreeMap<&'a str, Int>;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn coins(text: &str) -> Result<Coins<'_>> {
    let mut out = BTreeMap::new();
    if text != "-" {
        for coin in text.split(',') {
            let pos = coin
                .find(|c: char| !c.is_ascii_digit())
                .ok_or("missing denomination")?;
            let (n, denom) = coin.split_at(pos);
            out.insert(denom, n.parse()?);
        }
    }
    Ok(out)
}

fn parts<'a>(coins: &'a Coins<'_>) -> impl Iterator<Item = (&'a str, &'a Int)> {
    coins.iter().map(|(&d, n)| (d, n))
}

fn apply(sdk: SdkVersion, fields: &[&str]) -> Result<String> {
    let [normal, fast, first, next, initial, each, expedited] = fields else {
        return Err("invalid deposit row".into());
    };
    let ordinary = coins(normal)?;
    let special = coins(fast)?;
    let minimum = if expedited.parse()? {
        &special
    } else {
        &ordinary
    };
    let initial: LegacyDec = initial.parse()?;
    let each: LegacyDec = each.parse()?;
    let mut paid = Coins::new();
    let mut voting = false;
    for (stage, text) in [("first", *first), ("next", *next)] {
        if stage == "next" && text == "-" {
            continue;
        }
        let payment = coins(text)?;
        let short = |rule, ratio: &LegacyDec| {
            deposit_shortfall(sdk, rule, parts(&payment), parts(minimum), ratio)
        };
        if stage == "first" && short(DepositRule::Initial, &initial)?.is_some() {
            return Ok("first:gov/16".to_owned());
        }
        if !deposit_denoms_allowed(sdk, ordinary.keys().copied(), payment.keys().copied()) {
            return Ok(format!("{stage}:gov/23"));
        }
        if short(DepositRule::Each, &each)?.is_some() {
            return Ok(format!("{stage}:gov/16"));
        }
        for (denom, amount) in payment {
            let entry = paid.entry(denom).or_default();
            *entry = entry.checked_add(&amount)?;
        }
        voting |= is_all_gte(parts(&paid), parts(minimum));
    }
    let total = parts(&paid)
        .map(|(d, n)| format!("{n}{d}"))
        .collect::<Vec<_>>()
        .join(",");
    let status = if voting { 2 } else { 1 };
    Ok(format!("{status}:{total}"))
}

#[test]
fn deposit_validation_totals_and_activation_match_each_go_keeper() -> Result<()> {
    for &sdk in SdkVersion::SUPPORTED {
        let (fixture, count) = match sdk.store_layout() {
            StoreLayout::Legacy => (include_str!("fixtures/deposits-legacy.tsv"), 31),
            StoreLayout::Collections => (include_str!("fixtures/deposits.tsv"), 62),
        };
        assert_eq!(fixture.lines().count(), count);
        for line in fixture.lines() {
            let mut fields: Vec<_> = line.split('\t').collect();
            let expected = fields.pop().ok_or("missing outcome")?;
            assert_eq!(apply(sdk, &fields)?, expected, "{sdk:?} {line}");
        }
    }
    Ok(())
}

#[test]
fn diagnostics_retain_all_thresholds_and_rounding_depends_on_the_stage() -> Result<()> {
    let minimum = coins("1uatom,3uosmo,5utia")?;
    let ratio: LegacyDec = "0.5".parse()?;
    for (rule, amounts) in [
        (DepositRule::Initial, [0, 2, 2]),
        (DepositRule::Each, [0, 1, 2]),
    ] {
        let required = deposit_shortfall(
            SdkVersion::UpstreamV0_53_9,
            rule,
            [],
            parts(&minimum),
            &ratio,
        )?
        .ok_or("empty deposit accepted")?;
        let expected = ["uatom", "uosmo", "utia"]
            .into_iter()
            .zip(amounts.map(|i| Int::from(i64::from(i))))
            .collect::<Vec<_>>();
        assert_eq!(required, expected);
    }
    Ok(())
}
