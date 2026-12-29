//! Repeated SDK additions, including native Wasm coin lists.
use cosmos_sdk_coins::CoinTotals;
use cosmos_sdk_math::Int;

#[test]
fn wasm_keeper_lists() -> Result<(), Box<dyn std::error::Error>> {
    let cases = include_str!("fixtures/wasm-coins.tsv");
    assert_eq!(cases.lines().count(), 10);
    for case in cases.lines() {
        let (raw, expected) = case.split_once('\t').ok_or("missing expected list")?;
        let mut total = CoinTotals::default();
        if raw != "-" {
            for text in raw.split(',') {
                let (denom, units) = text.split_once('=').ok_or("missing amount")?;
                total.add(denom.to_owned(), Int::parse(units)?)?;
            }
        }
        let got = total
            .into_iter()
            .map(|(denom, amount)| format!("{denom}={amount}"))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(if got.is_empty() { "-" } else { &got }, expected, "{raw}");
    }
    Ok(())
}

#[test]
fn a_failed_add_keeps_the_previous_sum_and_zero_totals_disappear()
-> Result<(), Box<dyn std::error::Error>> {
    let max = Int::parse(&format!("0x{}", "f".repeat(64)))?;
    let mut totals = CoinTotals::default();
    totals.add("uosmo".into(), max.clone())?;
    totals.add("utia".into(), Int::from_u64(17))?;
    assert!(totals.add("uosmo".into(), Int::from_u64(1)).is_err());
    totals.add("utia".into(), Int::from_i64(-17))?;
    assert_eq!(
        totals.into_iter().collect::<Vec<_>>(),
        vec![("uosmo".to_owned(), max)]
    );
    Ok(())
}
