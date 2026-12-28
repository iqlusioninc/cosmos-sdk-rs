//! Compare unbond validation and share removal with the real Go keepers.

use cosmos_sdk_coins::staking::{ExchangeRate, RedemptionError};
use cosmos_sdk_math::{Int, LegacyDec};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn redemption_traces_match_go() -> Result {
    let mut count = 0;
    for row in include_str!("fixtures/redemption.tsv").lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [tokens, supply, held, requested, expected @ ..] = fields.as_slice() else {
            return Err("short staking trace".into());
        };
        let tokens = Int::parse(tokens)?;
        let supply = LegacyDec::from_str_go(supply)?;
        let rate = ExchangeRate {
            tokens: &tokens,
            shares: &supply,
        };
        let approved = rate.unbond_shares(&Int::parse(requested)?, &LegacyDec::from_str_go(held)?);
        match expected {
            ["insufficient delegation shares"] => {
                assert_eq!(approved, Err(RedemptionError::NoBacking));
            }
            ["invalid shares amount: invalid request"] => {
                assert_eq!(approved, Err(RedemptionError::ExceedsDelegation));
            }
            [redeemed, payout, left, remaining] => {
                let redeemed_shares = approved?;
                assert_eq!(redeemed_shares.to_string(), *redeemed, "{row}");
                let result = rate.remove_shares(&redeemed_shares)?;
                assert_eq!(result.payout.to_string(), *payout, "{row}");
                assert_eq!(result.tokens.to_string(), *left, "{row}");
                assert_eq!(result.shares.to_string(), *remaining, "{row}");
            }
            _ => return Err(format!("unrecognized staking trace {row}").into()),
        }
        count += 1;
    }
    assert_eq!(count, 80);
    Ok(())
}

#[test]
fn rejects_overdraw_and_keeps_the_last_token_dust() -> Result {
    let tokens = Int::from_u64(7);
    let supply = LegacyDec::new(3);
    let rate = ExchangeRate {
        tokens: &tokens,
        shares: &supply,
    };
    assert_eq!(
        rate.remove_shares(&LegacyDec::new(4)),
        Err(RedemptionError::ExceedsValidator)
    );
    let approved = rate.unbond_shares(&Int::from_u64(3), &supply)?;
    let partial = rate.remove_shares(&approved)?;
    assert_eq!(partial.payout, Int::from_u64(2));
    let remaining = ExchangeRate {
        tokens: &partial.tokens,
        shares: &partial.shares,
    };
    let last = remaining.remove_shares(&partial.shares)?;
    assert_eq!(last.payout, Int::from_u64(5));
    assert!(last.tokens.is_zero());
    assert!(last.shares.is_zero());
    Ok(())
}
