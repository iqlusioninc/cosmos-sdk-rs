//! Compare decisions, remaining spend limits and metering with the three SDK keepers.
use cosmos_sdk_coins::bank::{RemainingLimit, SendDecision, SpendError};
use cosmos_sdk_math::Int;
use std::error::Error;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn coins(s: &str) -> TestResult<Vec<(&str, Int)>> {
    s.split(',')
        .map(|coin| {
            let i = coin
                .find(|c: char| c.is_ascii_alphabetic())
                .ok_or("missing denom")?;
            Ok((&coin[i..], Int::parse(&coin[..i])?))
        })
        .collect()
}

fn entries<'a>(values: &'a [(&'a str, Int)]) -> impl Iterator<Item = (&'a str, &'a Int)> + Clone {
    values.iter().map(|(d, n)| (*d, n))
}

#[test]
fn same_decision_gas_and_remainder_as_go() -> TestResult {
    let cases = include_str!("fixtures/send-authorization.tsv");
    assert_eq!(cases.lines().count(), 108);
    for row in cases.lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [limit, amount, list, to, status, remainder, gas] = fields.as_slice() else {
            return Err("bad fixture".into());
        };
        let limit = coins(limit)?;
        let amount = coins(amount)?;
        let recipients = list
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let mut used = 0;
        let result = RemainingLimit::subtract(entries(&limit), entries(&amount))?.authorize(
            to,
            &recipients,
            |cost| {
                used += cost;
                Ok::<_, &'static str>(())
            },
        )?;
        let decision = match result {
            SendDecision::Exceeded => "exceeded",
            SendDecision::Denied => "denied",
            SendDecision::Delete => "delete",
            SendDecision::Update(coins_left) => {
                assert_eq!(coins_left, coins(remainder)?, "{row}");
                "update"
            }
        };
        assert_eq!(decision, *status, "{row}");
        assert_eq!(used, gas.parse::<u64>()?, "{row}");
    }
    Ok(())
}

#[test]
fn detects_order_before_arithmetic_and_keeps_negative_differences() -> TestResult {
    let max = Int::parse(
        "115792089237316195423570985008687907853269984665640564039457584007913129639935",
    )?;
    let one = Int::from_u64(1);
    let overflow = [("aaa", &max), ("aaa", &one)];
    let unordered = [("bbb", &one), ("aaa", &one)];
    assert_eq!(
        RemainingLimit::subtract(unordered.into_iter(), unordered.into_iter()),
        Err(SpendError::LimitOrder)
    );
    assert_eq!(
        RemainingLimit::subtract(overflow.into_iter(), unordered.into_iter()),
        Err(SpendError::PaymentOrder)
    );
    assert!(matches!(
        RemainingLimit::subtract(overflow.into_iter(), [("aaa", &one)].into_iter()),
        Err(SpendError::Arithmetic(_))
    ));
    let diff = RemainingLimit::subtract(
        [("aaa", &one)].into_iter(),
        [("aaa", &one), ("bbb", &one)].into_iter(),
    )?;
    assert!(diff.exceeded());
    assert_eq!(diff.into_coins(), [("bbb", one.neg())]);
    Ok(())
}

#[test]
fn an_unpaid_recipient_check_cannot_grant_permission() -> TestResult {
    let limit = coins("10uatom")?;
    let send = coins("1uatom")?;
    let left = RemainingLimit::subtract(entries(&limit), entries(&send))?;
    let mut used = 0;
    let result = left.authorize("B", &["A".to_owned(), "B".to_owned()], |cost| {
        used += cost;
        if used > 10 {
            return Err("out of gas");
        }
        Ok(())
    });
    assert_eq!(result, Err("out of gas"));
    assert_eq!(used, 20);
    Ok(())
}
