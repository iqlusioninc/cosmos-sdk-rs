//! The Go fixtures credit the same seven tokens in commit order under
//! all supported SDKs. The legacy proposer's share is zero in this set.

use cosmos_sdk_coins::{
    DecCoin,
    distribution::{Allocation, AllocationError},
};
use cosmos_sdk_math::LegacyDec;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fees(amount: i64) -> Vec<DecCoin> {
    vec![DecCoin::new("uatom", LegacyDec::new(amount))]
}

fn amount(coins: &[DecCoin]) -> LegacyDec {
    coins
        .first()
        .map_or_else(LegacyDec::zero, |coin| coin.amount.clone())
}

#[test]
fn rewards_and_community_remainder_match_go() -> TestResult {
    let mut count = 0;
    for row in include_str!("fixtures/voters.tsv").lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [tax, powers, rewards, community] = fields.as_slice() else {
            return Err("bad voter row".into());
        };
        let powers = powers
            .split(',')
            .map(str::parse::<i64>)
            .collect::<Result<Vec<_>, _>>()?;
        let votes = powers
            .iter()
            .enumerate()
            .map(|(i, &power)| Ok(([u8::try_from(i)?], power)))
            .collect::<Result<Vec<_>, std::num::TryFromIntError>>()?;
        let plan = Allocation::new(&fees(7), &LegacyDec::from_str_go(tax)?, powers.iter().sum())?;
        let mut credited = Vec::new();
        let remaining = plan.distribute(
            &mut credited,
            fees(7),
            votes.iter().map(|(a, p)| (a.as_slice(), *p)),
            |log, address| {
                assert_eq!(log.len(), usize::from(address[0]));
                Ok::<_, &str>(address[0])
            },
            |log, id, reward| {
                assert_eq!(log.len(), usize::from(id));
                log.push(amount(reward).to_string());
                Ok(())
            },
        )?;
        assert_eq!(credited.join(","), *rewards, "{row}");
        assert_eq!(amount(&remaining).to_string(), *community, "{row}");
        count += 1;
    }
    assert_eq!(count, 16);
    Ok(())
}

#[test]
fn previous_proposer_is_deducted_only_when_paid() -> TestResult {
    let plan = Allocation::with_proposer(
        &fees(10),
        &LegacyDec::from_str_go("0.1")?,
        &LegacyDec::from_str_go("0.2")?,
        1,
    )?;
    for (available, expected) in [(8, 1), (10, 3)] {
        let remaining = plan.distribute(
            &mut (),
            fees(available),
            [(b"a".as_slice(), 1)],
            |(), _| Ok::<_, &str>(()),
            |(), (), reward| {
                assert_eq!(reward, &fees(7));
                Ok(())
            },
        )?;
        assert_eq!(remaining, fees(expected));
    }
    Ok(())
}

#[test]
fn a_failed_lookup_precedes_arithmetic_and_stops_the_walk() -> TestResult {
    let plan = Allocation::new(&fees(10), &LegacyDec::zero(), 0)?;
    let mut calls = Vec::new();
    let result = plan.distribute(
        &mut calls,
        fees(10),
        [(b"a".as_slice(), 1), (b"b".as_slice(), 2)],
        |calls, a| {
            calls.push(a[0]);
            Err::<(), _>("lookup")
        },
        |calls, (), _| {
            calls.push(b'!');
            Ok(())
        },
    );
    assert_eq!(result, Err(AllocationError::Keeper("lookup")));
    assert_eq!(calls, b"a");
    Ok(())
}

#[test]
fn credit_errors_take_precedence_over_a_negative_remainder() -> TestResult {
    let plan = Allocation::new(&fees(10), &LegacyDec::zero(), 1)?;
    for fail in [true, false] {
        let mut calls = Vec::new();
        let result = plan.distribute(
            &mut calls,
            fees(1),
            [(b"a".as_slice(), 1), (b"b".as_slice(), 2)],
            |calls, a| {
                calls.push(a[0]);
                Ok(a[0])
            },
            |calls, id, reward| {
                assert_eq!(reward, &fees(10));
                calls.push(id);
                if fail { Err("credit") } else { Ok(()) }
            },
        );
        let error = if fail {
            AllocationError::Keeper("credit")
        } else {
            AllocationError::NegativeAmount
        };
        assert_eq!(result, Err(error));
        assert_eq!(calls, b"aa");
    }
    Ok(())
}

#[test]
fn failed_share_calculation_prevents_credit() -> TestResult {
    let plan = Allocation::new(&fees(10), &LegacyDec::zero(), 0)?;
    let mut credited = false;
    let result = plan.distribute(
        &mut credited,
        fees(10),
        [(b"a".as_slice(), 1)],
        |_, _| Ok::<_, &str>(()),
        |called, (), _| {
            *called = true;
            Ok(())
        },
    );
    assert_eq!(
        result,
        Err(AllocationError::Math(
            cosmos_sdk_math::MathError::DivideByZero
        ))
    );
    assert!(!credited);
    Ok(())
}
