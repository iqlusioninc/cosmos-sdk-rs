//! Fixed values for valid sets were checked with both cosmos-sdk v0.53.9
//! and celestiaorg/cosmos-sdk v0.52.12. Additional cases exercise the
//! behavior of existing Rust keepers on signed and noncanonical inputs.

use cosmos_sdk_coins::{
    DecCoin, add, distribution::Allocation, intersect, mul, mul_truncate, quo_truncate, safe_sub,
    truncate,
};
use cosmos_sdk_math::{LegacyDec, MathError, Result};

fn decimal(text: &str) -> Result<LegacyDec> {
    LegacyDec::from_str_go(text)
}

fn coin(name: &str, amount: i64) -> DecCoin {
    DecCoin::new(name, LegacyDec::new(amount))
}

fn atoms(name: &str, amount: i64) -> Result<DecCoin> {
    Ok(DecCoin::new(name, LegacyDec::new_with_prec(amount, 18)?))
}

#[test]
fn merges_sorted_sets_and_drops_exact_cancellations() -> Result<()> {
    let left = [coin("aaa", 1), coin("bbb", 2), coin("ddd", 0)];
    let right = [coin("bbb", 2), coin("ccc", 3), coin("eee", 0)];
    assert_eq!(
        add(&left, &right)?,
        [coin("aaa", 1), coin("bbb", 4), coin("ccc", 3)]
    );
    let (difference, negative) = safe_sub(&left, &right)?;
    assert!(negative);
    assert_eq!(difference, [coin("aaa", 1), coin("ccc", -3)]);
    assert_eq!(safe_sub(&left, &left)?, (vec![], false));
    Ok(())
}

#[test]
fn commission_rounds_but_a_reward_product_truncates() -> Result<()> {
    let input = [atoms("aaa", 25)?, atoms("bbb", 35)?];
    let rate = decimal("0.1")?;
    assert_eq!(mul(&input, &rate)?, [atoms("aaa", 2)?, atoms("bbb", 4)?]);
    assert_eq!(
        mul_truncate(&input, &rate)?,
        [atoms("aaa", 2)?, atoms("bbb", 3)?]
    );
    assert_eq!(
        quo_truncate(&input, &LegacyDec::new(10))?,
        [atoms("aaa", 2)?, atoms("bbb", 3)?]
    );
    assert_eq!(
        quo_truncate(&[], &LegacyDec::zero()),
        Err(MathError::DivideByZero)
    );
    Ok(())
}

#[test]
fn duplicates_round_individually_before_adding() -> Result<()> {
    let input = [
        atoms("bbb", 5)?,
        coin("aaa", 1),
        atoms("bbb", 5)?,
        coin("aaa", 2),
    ];
    let expected = [DecCoin::new("aaa", decimal("0.3")?)];
    let rate = decimal("0.1")?;
    assert_eq!(mul(&input, &rate)?, expected);
    assert_eq!(mul_truncate(&input, &rate)?, expected);
    assert_eq!(quo_truncate(&input, &LegacyDec::new(10))?, expected);
    Ok(())
}

#[test]
fn preserves_first_cap_and_left_order() {
    let left = [
        coin("ddd", 7),
        coin("aaa", 3),
        coin("aaa", 5),
        coin("bbb", -1),
    ];
    let caps = [
        coin("aaa", 2),
        coin("ddd", 0),
        coin("aaa", 4),
        coin("ddd", 8),
    ];
    let expected = [coin("aaa", 2), coin("aaa", 2), coin("bbb", -1)];
    assert_eq!(intersect(&left, &caps), expected);
    let ordered = [
        coin("aaa", 2),
        coin("aaa", 4),
        coin("ddd", 0),
        coin("ddd", 8),
    ];
    assert_eq!(intersect(&left[1..], &ordered), expected);
}

#[test]
fn fractional_coins_are_never_carried_into_the_integral_set() -> Result<()> {
    let input = [
        DecCoin::new("bbb", decimal("1.5")?),
        coin("aaa", 2),
        DecCoin::new("bbb", decimal("2.75")?),
    ];
    let (whole, change) = truncate(&input, |name, amount| format!("{amount}{name}"))?;
    assert_eq!(whole, ["2aaa", "3bbb"]);
    assert_eq!(change, [DecCoin::new("bbb", decimal("1.25")?)]);
    Ok(())
}

#[test]
fn later_cancellation_cannot_mask_overflow() {
    let input = [
        DecCoin::new("ucoin", LegacyDec::max_value()),
        coin("ucoin", 1),
        coin("ucoin", -1),
    ];
    assert!(mul(&input, &LegacyDec::one()).is_err());
    assert!(truncate(&input, |_, n| n).is_err());
}

#[test]
fn canonical_products_keep_order_and_skip_zeros() -> Result<()> {
    let input: Vec<_> = (0..4096)
        .map(|i| coin(&format!("denom{i:04}"), i % 2))
        .collect();
    let products = mul_truncate(&input, &LegacyDec::new(3))?;
    assert_eq!(products.len(), 2048);
    assert_eq!(products.first(), Some(&coin("denom0001", 3)));
    assert_eq!(products.last(), Some(&coin("denom4095", 3)));
    assert!(products.is_sorted_by(|x, y| x.denom < y.denom));
    Ok(())
}

#[test]
fn reserves_community_tax_then_truncates_the_power_fraction() -> Result<()> {
    let fees = [
        coin("uatom", 9),
        coin("uosmo", 101),
        DecCoin::new("utia", decimal("1.200000000000000001")?),
    ];
    let allocation = Allocation::new(&fees, &decimal("0.02")?, 7)?;
    let reward = allocation.reward(1)?;
    assert_eq!(
        reward,
        [
            DecCoin::new("uatom", decimal("1.259999999999999998")?),
            DecCoin::new("uosmo", decimal("14.139999999999999985")?),
            DecCoin::new("utia", decimal("0.167999999999999999")?),
        ]
    );
    let commission = mul(&reward, &decimal("0.15")?)?;
    assert_eq!(commission[0], DecCoin::new("uatom", decimal("0.189")?));
    assert_eq!(allocation.reward(0)?, Vec::<DecCoin>::new());
    let all_tax = Allocation::new(&fees, &LegacyDec::one(), 7)?;
    assert_eq!(all_tax.reward(4)?, Vec::<DecCoin>::new());
    assert_eq!(
        Allocation::new(&[], &LegacyDec::zero(), 0)?.reward(0),
        Err(MathError::DivideByZero)
    );
    Ok(())
}

#[test]
fn legacy_proposer_share_reduces_the_voter_budget() -> Result<()> {
    let allocation = Allocation::with_proposer(
        &[coin("uatom", 9), coin("uosmo", 101)],
        &decimal("0.02")?,
        &decimal("0.010123456789012345")?,
        7,
    )?;
    assert_eq!(
        allocation.reward(2)?,
        [
            DecCoin::new("uatom", decimal("2.493968253971111110")?),
            DecCoin::new("uosmo", decimal("27.987865961231358016")?),
        ]
    );
    Ok(())
}

#[test]
fn reward_intervals_stop_at_negative_ratios_and_apply_slashes_in_order() -> Result<()> {
    use cosmos_sdk_coins::distribution::{after_slash, between};

    let start = [coin("aaa", 1)];
    let end = [coin("aaa", 2), coin("bbb", 3)];
    let stake = after_slash(&decimal("5.000000000000000001")?, &decimal("0.2")?)?;
    assert_eq!(stake, LegacyDec::new(4));
    assert_eq!(
        between(&start, &end, &stake)?,
        Some(vec![coin("aaa", 4), coin("bbb", 12)])
    );
    assert_eq!(between(&end, &start, &stake)?, None);
    assert_eq!(between(&start, &end, &stake.neg())?, None);
    Ok(())
}

#[test]
fn stake_rounding_allowance_is_one_sided_and_inclusive() -> Result<()> {
    use cosmos_sdk_coins::distribution::reconcile_stake;

    let current = LegacyDec::one();
    assert_eq!(
        reconcile_stake(LegacyDec::zero(), &current)?,
        Some(LegacyDec::zero())
    );
    assert_eq!(
        reconcile_stake(decimal("1.000000000000000003")?, &current)?,
        Some(current.clone())
    );
    assert_eq!(
        reconcile_stake(decimal("1.000000000000000004")?, &current)?,
        None
    );
    // Skip the tolerance addition when it cannot affect the answer.
    let max = LegacyDec::max_value();
    assert_eq!(reconcile_stake(max.clone(), &max)?, Some(max));
    Ok(())
}
