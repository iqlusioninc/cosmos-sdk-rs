//! Compare fee deductions and grant mutations with both versions of the Go module.

use cosmos_sdk_coins::{
    bank::{RemainingLimit, SpendError},
    feegrant::{Basic, Decision, Limit, Periodic},
};
use cosmos_sdk_math::Int;
use std::error::Error;

type Coin = (String, Int);

fn coins(spec: &str) -> Vec<Coin> {
    if spec == "empty" || spec == "-" {
        return vec![];
    }
    ["a", "b"]
        .into_iter()
        .filter_map(|name| {
            let amount = u64::try_from(spec.matches(name).count()).ok()?;
            (amount > 0).then(|| (name.to_owned(), Int::from_u64(amount)))
        })
        .collect()
}

fn balance(input: &[Coin]) -> String {
    let amount = |denom: &str| {
        input
            .iter()
            .find(|(name, _)| name == denom)
            .map_or_else(|| "0".to_owned(), |(_, value)| value.to_string())
    };
    format!("{},{}", amount("a"), amount("b"))
}

fn subtract(left: &[Coin], right: &[Coin]) -> Result<(Vec<Coin>, bool), SpendError> {
    let difference = RemainingLimit::subtract(
        left.iter().map(|(d, n)| (d.as_str(), n)),
        right.iter().map(|(d, n)| (d.as_str(), n)),
    )?;
    let negative = difference.exceeded();
    Ok((
        difference
            .into_coins()
            .into_iter()
            .map(|(d, n)| (d.to_owned(), n))
            .collect(),
        negative,
    ))
}

fn decision(result: Decision) -> String {
    let name = |limit| match limit {
        Limit::Basic => "basic allowance",
        Limit::Period => "period limit",
        Limit::Absolute => "absolute limit",
    };
    match result {
        Decision::Keep => "false/ok".to_owned(),
        Decision::Remove => "true/ok".to_owned(),
        Decision::Expired(limit) => format!("true/expired/{}", name(limit)),
        Decision::Exceeded(limit) => format!("false/exceeded/{}", name(limit)),
    }
}

#[test]
fn go_acceptance_changes_and_reset_deadlines() -> Result<(), Box<dyn Error>> {
    let rows = include_str!("fixtures/feegrant-accept.tsv");
    assert_eq!(rows.lines().count(), 300);
    for line in rows.lines() {
        let row: Vec<_> = line.split('\t').collect();
        let [
            kind,
            limit,
            fee,
            now,
            expiry,
            status,
            left,
            period_left,
            next,
        ] = row.as_slice()
        else {
            return Err("invalid allowance row".into());
        };
        let mut funds = coins(limit);
        let fee = coins(fee);
        let now = now.parse()?;
        let basic = Basic {
            expiration_ns: Some(expiry.parse()?),
            spend_limit: (*limit != "-").then_some(&mut funds),
        };
        let result = match *kind {
            "basic" => basic.accept(now, &fee, subtract)?,
            "periodic" => {
                let mut remaining = coins("a");
                let mut grant = Periodic {
                    basic,
                    period_ns: 10,
                    reset_ns: 100,
                    spend_limit: &coins("aa"),
                    can_spend: &mut remaining,
                };
                let result = grant.accept(now, &fee, subtract)?;
                assert_eq!(grant.reset_ns.to_string(), *next, "{line}");
                assert_eq!(balance(&remaining), *period_left, "{line}");
                result
            }
            _ => return Err("unknown allowance kind".into()),
        };
        assert_eq!(decision(result), *status, "{line}");
        assert_eq!(balance(&funds), *left, "{line}");
    }
    Ok(())
}

#[test]
fn unrestricted_basic_allowance_does_not_decode_fees() {
    let grant = Basic::<Coin> {
        expiration_ns: None,
        spend_limit: None,
    };
    let result = grant.accept(0, &[], |_, _| Err("unexpected subtraction"));
    assert_eq!(result, Ok(Decision::Keep));
}
