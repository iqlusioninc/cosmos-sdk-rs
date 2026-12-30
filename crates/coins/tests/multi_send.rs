//! Run Go message count checks before decoding the party coin sets.
use cosmos_sdk_coins::{
    CoinTotals,
    bank::{MultiSendError, check_multi_send_counts, check_multi_send_totals},
};
use cosmos_sdk_math::Int;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

fn diagnostic(error: &MultiSendError) -> String {
    match error.code() {
        Some(code) => format!("{code}: {error}"),
        None => format!("panic: {error}"),
    }
}

fn total(parties: &str) -> Result<CoinTotals, String> {
    let mut totals = CoinTotals::default();
    for party in parties.split_ascii_whitespace() {
        for value in party.split(',') {
            let (denom, amount) = value.split_once(':').ok_or("missing amount")?;
            let n = Int::unmarshal(amount.as_bytes()).map_err(|err| err.to_string())?;
            totals
                .add(denom.to_owned(), n)
                .map_err(|err| format!("panic: {}", err.panic_message()))?;
        }
    }
    Ok(totals)
}

fn outcome(sdk: SdkVersion, inputs: &str, outputs: &str) -> Result<(), String> {
    check_multi_send_counts(
        sdk,
        inputs.split_ascii_whitespace().count(),
        outputs.split_ascii_whitespace().count(),
    )
    .map_err(|error| diagnostic(&error))?;
    check_multi_send_totals(sdk, total(inputs)?, total(outputs)?)
        .map_err(|error| diagnostic(&error))
}

#[test]
fn check_multi_send_in_go_order() -> Result<(), &'static str> {
    for &sdk in SdkVersion::SUPPORTED {
        let fixtures = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/multi-legacy.tsv")
        } else {
            include_str!("fixtures/multi.tsv")
        };
        assert_eq!(fixtures.lines().count(), 20);
        for row in fixtures.lines() {
            let mut fields = row.split('\t');
            let inputs = fields.next().ok_or("missing inputs")?;
            let outputs = fields.next().ok_or("missing outputs")?;
            let want = fields.next().ok_or("missing expected result")?;
            assert!(fields.next().is_none());
            let result = outcome(sdk, inputs, outputs);
            assert_eq!(
                result.as_ref().err().map_or("ok", String::as_str),
                want,
                "{sdk:?} {row}"
            );
        }
    }
    Ok(())
}
