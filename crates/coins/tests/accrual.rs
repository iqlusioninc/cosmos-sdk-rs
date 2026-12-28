//! Compare `CalculateDelegationRewards` and the exact period reads with Go.
use cosmos_sdk_coins::DecCoin;
use cosmos_sdk_coins::distribution::{AccrualError, DelegationRewards};
use cosmos_sdk_math::LegacyDec;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn slash_intervals_and_the_final_stake_match_the_keepers() -> Result<()> {
    let mut count = 0;
    for line in include_str!("fixtures/accruals.tsv").lines() {
        let row: Vec<_> = line.split('\t').collect();
        let [start, current, ratios, events, fraction, expected, periods] = row.as_slice() else {
            return Err(line.into());
        };
        let mut rewards = DelegationRewards::new(2, LegacyDec::from_str_go(start)?);
        let mut reads = Vec::new();
        let mut lookup = |period: u64| -> Result<Vec<DecCoin>> {
            reads.push(period.to_string());
            let index = usize::try_from(period.checked_sub(2).ok_or(line)?)?;
            let value = ratios.split(',').nth(index).ok_or(line)?;
            Ok(vec![DecCoin::new("uatom", LegacyDec::from_str_go(value)?)])
        };
        for p in events.chars() {
            let event = u64::from(p.to_digit(10).ok_or(line)?);
            let parse = || -> Result<_> { Ok(LegacyDec::from_str_go(fraction)?) };
            rewards.slash(event, parse, &mut lookup)?;
        }
        let stake = LegacyDec::from_str_go(current)?;
        let result = rewards.finish(6, &stake, lookup);
        assert_eq!(reads.join(","), *periods, "{line}");
        if *expected == "mismatch" {
            assert!(matches!(result, Err(AccrualError::StakeMismatch)));
        } else {
            assert_eq!(
                result?,
                [DecCoin::new("uatom", LegacyDec::from_str_go(expected)?)],
                "{line}"
            );
        }
        count += 1;
    }
    assert_eq!(count, 21);
    Ok(())
}

#[test]
fn old_events_are_lazy_and_failed_reads_do_not_advance_the_period() {
    let mut rewards = DelegationRewards::new(7, LegacyDec::one());
    let missing = || Err::<LegacyDec, _>("fraction");
    let mut periods = Vec::new();
    let mut read = |p| {
        periods.push(p);
        if p == 9 {
            return Err("history");
        }
        Ok(vec![DecCoin::new("uatom", LegacyDec::new(2))])
    };
    assert_eq!(rewards.slash(7, missing, &mut read), Ok(()));
    assert_eq!(
        rewards.slash(9, missing, &mut read),
        Err(AccrualError::Source("history"))
    );
    assert_eq!(
        rewards.slash(8, missing, &mut read),
        Err(AccrualError::Source("fraction"))
    );
    assert_eq!(rewards.finish(10, &LegacyDec::one(), read), Ok(Vec::new()));
    assert_eq!(periods, [7, 9, 7, 8, 7, 10]);
}

#[test]
fn invalid_intervals_do_not_access_history() {
    let unavailable = |_| -> std::result::Result<Vec<DecCoin>, ()> { Err(()) };
    let current = LegacyDec::one();
    let backwards = DelegationRewards::new(7, current.clone());
    assert_eq!(
        backwards.finish(6, &current, unavailable),
        Err(AccrualError::ReversedPeriod)
    );
    let negative = DelegationRewards::new(7, LegacyDec::new(-1));
    assert_eq!(
        negative.finish(8, &current, unavailable),
        Err(AccrualError::NegativeStake)
    );
}

#[test]
fn a_decreasing_ratio_rejects_the_whole_interval() {
    let stake = LegacyDec::one();
    let mut rewards = DelegationRewards::new(7, stake.clone());
    let read = |period| -> std::result::Result<_, ()> {
        let value = if period == 9 { 3 } else { 4 };
        Ok([
            DecCoin::new("uatom", LegacyDec::new(value)),
            DecCoin::new("uosmo", LegacyDec::new(5)),
        ])
    };
    let fraction = || Ok(LegacyDec::one());
    assert_eq!(
        rewards.slash(9, fraction, read),
        Err(AccrualError::NegativeRewards)
    );
    assert_eq!(rewards.finish(10, &stake, read), Ok(Vec::new()));
}
