//! Match Validator.AddTokensFromDel, including its no-backing error.
use cosmos_sdk_coins::staking::{ExchangeError, ExchangeRate};
use cosmos_sdk_math::{Int, LegacyDec, MathError};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn issues_match_go_validators() -> Result {
    let rows = include_str!("fixtures/issuance.tsv");
    assert_eq!(rows.lines().count(), 70);
    for row in rows.lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [tokens, supply, deposit, expected @ ..] = fields.as_slice() else {
            return Err(format!("invalid validator input {row}").into());
        };
        let rate = ExchangeRate {
            tokens: &Int::parse(tokens)?,
            shares: &LegacyDec::from_str_go(supply)?,
        };
        let result = rate.add_tokens_from_delegation(&Int::parse(deposit)?);
        match expected {
            ["no backing"] => assert_eq!(result, Err(ExchangeError::NoBacking), "{row}"),
            [issued, tokens, shares] => {
                let update = result?;
                assert_eq!(update.issued.to_string(), *issued, "{row}");
                assert_eq!(update.tokens.to_string(), *tokens, "{row}");
                assert_eq!(update.shares.to_string(), *shares, "{row}");
            }
            _ => return Err(format!("invalid validator output {row}").into()),
        }
    }
    Ok(())
}

#[test]
fn the_new_token_balance_must_fit_before_returning_shares() -> Result {
    let tokens = Int::parse("0xffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff")?;
    let rate = ExchangeRate {
        tokens: &tokens,
        shares: &LegacyDec::zero(),
    };
    assert_eq!(
        rate.add_tokens_from_delegation(&Int::from_u64(1)),
        Err(ExchangeError::Arithmetic(MathError::IntOverflow))
    );
    Ok(())
}
