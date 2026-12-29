//! Staking conversion, rounding and overflow cases.

use cosmos_sdk_coins::staking::ExchangeRate;
use cosmos_sdk_math::{Int, LegacyDec, MathError, Result};

#[test]
fn first_delegation_starts_at_par() -> Result<()> {
    let rate = ExchangeRate {
        tokens: &Int::zero(),
        shares: &LegacyDec::zero(),
    };
    assert!(!rate.is_invalid());
    assert_eq!(rate.issued(&Int::from_u64(7))?, LegacyDec::new(7));
    let invalid = ExchangeRate {
        shares: &LegacyDec::one(),
        ..rate
    };
    assert!(invalid.is_invalid());
    assert_eq!(invalid.issued(&Int::one()), Err(MathError::DivideByZero));
    Ok(())
}

#[test]
fn reward_stake_truncates_and_current_stake_rounds() -> Result<()> {
    let rate = ExchangeRate {
        tokens: &Int::from_u64(2),
        shares: &LegacyDec::new(3),
    };
    let one = LegacyDec::one();
    assert_eq!(
        rate.tokens_from_shares(&one)?,
        LegacyDec::from_str_go("0.666666666666666667")?
    );
    assert_eq!(
        rate.tokens_from_shares_truncated(&one)?,
        LegacyDec::from_str_go("0.666666666666666666")?
    );
    let amount = Int::from_u64(5);
    let issued = rate.issued(&amount)?;
    assert_eq!(issued, LegacyDec::from_str_go("7.5")?);
    assert_eq!(rate.shares_from_tokens_truncated(&amount)?, issued);
    Ok(())
}

#[test]
fn retains_intermediate_overflow_and_empty_supply_errors() {
    let rate = ExchangeRate {
        tokens: &Int::from_u64(2),
        shares: &LegacyDec::max_value(),
    };
    assert!(rate.issued(rate.tokens).is_err());
    assert!(rate.tokens_from_shares(rate.shares).is_err());
    let empty = ExchangeRate {
        shares: &LegacyDec::zero(),
        ..rate
    };
    assert_eq!(
        empty.tokens_from_shares(&LegacyDec::one()),
        Err(MathError::DivideByZero)
    );
}

// Run the keeper's jail decision after the delegation changed but before
// the validator's tokens and total supply of shares changed.
#[test]
fn self_delegation_matches_go_unbond() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let rows = include_str!("fixtures/self-delegation.tsv");
    assert_eq!(rows.lines().count(), 28);
    for row in rows.lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [tokens, supply, remaining, minimum, same, jailed, after] = fields.as_slice() else {
            return Err(format!("bad self-delegation row {row}").into());
        };
        let rate = ExchangeRate {
            tokens: &Int::unmarshal(tokens.as_bytes())?,
            shares: &LegacyDec::from_str_go(supply)?,
        };
        let owner = [0; 20];
        let op = if same.parse()? { owner } else { [1; 20] };
        let jailed = jailed.parse()?;
        let jail = rate.should_jail_after_unbond(
            &owner,
            &op,
            jailed,
            &LegacyDec::from_str_go(remaining)?,
            &Int::unmarshal(minimum.as_bytes())?,
        )?;
        assert_eq!(jail, after.parse::<bool>()? && !jailed, "{row}");
    }
    Ok(())
}

// Already jailed validators and unrelated delegators skip the exchange
// calculation, including when the total share supply is zero.
#[test]
fn self_delegation_short_circuits_before_division() -> Result<()> {
    let rate = ExchangeRate {
        tokens: &Int::one(),
        shares: &LegacyDec::zero(),
    };
    let stake = LegacyDec::one();
    let minimum = Int::one();
    assert!(!rate.should_jail_after_unbond(&[0], &[1], false, &stake, &minimum)?);
    assert!(!rate.should_jail_after_unbond(&[0], &[0], true, &stake, &minimum)?);
    assert_eq!(
        rate.should_jail_after_unbond(&[0], &[0], false, &stake, &minimum),
        Err(MathError::DivideByZero)
    );
    Ok(())
}

#[test]
fn unbond_retains_a_zero_share_record_until_unbonded()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_coins::staking::BondStatus;

    let cases = include_str!("fixtures/last-share.tsv");
    assert_eq!(cases.lines().count(), 18);
    let rate = ExchangeRate {
        tokens: &Int::from_u64(2),
        shares: &LegacyDec::new(2),
    };
    for row in cases.lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [status, _, redeemed, removed] = fields.as_slice() else {
            return Err(format!("invalid last-share case {row}").into());
        };
        let phase = BondStatus::from_i32(status.parse()?);
        let next = rate.remove_shares(&LegacyDec::from_str_go(redeemed)?)?;
        assert_eq!(
            phase.remove_after_unbond(&next.shares),
            removed.parse::<bool>()?,
            "{row}"
        );
    }
    Ok(())
}
