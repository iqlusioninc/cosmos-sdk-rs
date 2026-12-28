//! Raw bytes returned by both wasmd `BankQuerier` implementations.

use cosmos_sdk_wasmd::bank::{AllBalances, ResponseTooLarge, single_coin};

const AMOUNT: &str = "18446744073709551615";

fn list(n: usize, denom: Option<&[u8]>, limit: usize) -> Result<Vec<u8>, ResponseTooLarge> {
    let mut coins = AllBalances::new(limit)?;
    if let Some(denom) = denom {
        coins.push(denom, AMOUNT)?;
    } else {
        for i in 0..n {
            coins.push(format!("u{i:04}").as_bytes(), &(i + 1).to_string())?;
        }
    }
    Ok(coins.finish())
}

#[test]
fn matches_both_wasmd_bank_queriers_at_exact_byte_limits() -> Result<(), Box<dyn std::error::Error>>
{
    let rows = include_str!("fixtures/bank.tsv");
    assert_eq!(rows.lines().count(), 16);
    for line in rows.lines() {
        let fields: Vec<_> = line.splitn(3, '\t').collect();
        assert_eq!(fields.len(), 3);
        let n: usize = fields[1].parse()?;
        let expected = fields[2].as_bytes();
        let (kind, hex) = fields[0].split_once('-').unwrap_or((fields[0], ""));
        let denom = (!hex.is_empty()).then(|| hex::decode(hex)).transpose()?;
        if kind == "all" {
            let encode = |limit| list(n, denom.as_deref(), limit);
            assert_eq!(encode(expected.len())?, expected);
            assert_eq!(encode(expected.len() - 1), Err(ResponseTooLarge));
        } else {
            assert!(matches!(kind, "balance" | "supply"));
            assert_eq!(
                single_coin(denom.as_deref().ok_or("no denomination")?, AMOUNT),
                expected
            );
        }
    }
    Ok(())
}

#[test]
fn a_rejected_row_never_leaves_a_partial_coin_or_separator() -> Result<(), ResponseTooLarge> {
    let mut coins = AllBalances::new(80)?;
    coins.push(b"uosmo", "123")?;
    assert_eq!(coins.push(b"&&&&&&&&&&&", "6"), Err(ResponseTooLarge));
    coins.push(b"uatom", "1")?;
    assert_eq!(
        coins.finish(),
        br#"{"amount":[{"denom":"uosmo","amount":"123"},{"denom":"uatom","amount":"1"}]}"#
    );
    Ok(())
}
