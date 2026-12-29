//! The Go bank keeper charges against spendable funds but debits the total.
use cosmos_sdk_coins::bank::{DebitError, debit_unlocked, spendable_coin};
use cosmos_sdk_math::Int;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn match_send_coins_on_locked_balances() -> Result<(), String> {
    for &version in SdkVersion::SUPPORTED {
        let cases = if version == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/debit-legacy.tsv")
        } else {
            include_str!("fixtures/debit.tsv")
        };
        assert_eq!(cases.lines().count(), 10);
        for row in cases.lines() {
            let mut parts = row.split('\t');
            let mut next_int = || -> Result<Int, String> {
                let n = parts
                    .next()
                    .ok_or("missing amount")?
                    .parse::<u64>()
                    .map_err(|_| "invalid amount")?;
                Ok(Int::from_u64(n))
            };
            let balance = next_int()?;
            let locked = next_int()?;
            let amount = next_int()?;
            let expected = next_int()?;
            let status = parts.next().ok_or("missing status")?;
            let query = parts.next().ok_or("missing spendable amount")?;
            let spendable = match spendable_coin(&balance, &locked) {
                Ok(value) => value.to_string(),
                Err(error) => format!("panic {error}"),
            };
            assert_eq!(spendable, query, "{version:?} {row}");
            assert!(parts.next().is_none());
            let (after, outcome) =
                match debit_unlocked(version, "utest", &balance, &locked, &amount) {
                    Ok(after) => (after, String::from("ok")),
                    Err(DebitError::NegativeCoin) => {
                        (balance, String::from("panic negative coin amount"))
                    }
                    Err(DebitError::InsufficientFunds(reason)) => {
                        (balance, format!("{reason}: insufficient funds"))
                    }
                    Err(DebitError::Arithmetic(e)) => return Err(e.to_string()),
                };
            assert_eq!(outcome, status, "{version:?} {row}");
            assert_eq!(after, expected, "{version:?} {row}");
        }
    }
    Ok(())
}
