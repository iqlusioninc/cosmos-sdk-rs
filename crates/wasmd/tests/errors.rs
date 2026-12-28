//! Go's wasmd error registry and its ABCI representation.
use cosmos_sdk_wasmd::errors::{CODESPACE, EXECUTE_FAILED, description, log};

#[test]
fn matches_both_pinned_keepers() -> Result<(), Box<dyn std::error::Error>> {
    let cases = include_str!("fixtures/errors.tsv");
    assert_eq!(cases.lines().count(), 52);
    for line in cases.lines() {
        let row = line.split('\t').collect::<Vec<_>>();
        let [space, code, context, expected] = row.as_slice() else {
            return Err("bad error fixture".into());
        };
        let code = code.parse::<u32>()?;
        assert_eq!(CODESPACE, *space);
        if context.is_empty() {
            assert_eq!(description(code), Some(*expected));
        }
        assert_eq!(log(code, context).as_deref(), Some(*expected));
    }
    assert_eq!(
        description(EXECUTE_FAILED),
        Some("execute wasm contract failed")
    );
    Ok(())
}

#[test]
fn unknown_or_retired_codes_remain_unclassified() {
    for code in [0, 1, 23, 24, 25, 26, 32, u32::MAX] {
        assert_eq!(description(code), None);
        assert_eq!(log(code, "reason"), None);
    }
}
