//! SDK account allocation results and ordered store operations.
use std::error::Error;

use cosmos_sdk_store::auth::{SequenceError, next_account_number};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

fn value(field: &str) -> Result<Option<Vec<u8>>, hex::FromHexError> {
    match field {
        "-" => Ok(None),
        "empty" => Ok(Some(Vec::new())),
        encoded => hex::decode(encoded).map(Some),
    }
}

#[test]
fn account_numbers_follow_the_pinned_keepers() -> Result<(), Box<dyn Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let cases = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => include_str!("fixtures/numbers-legacy.tsv"),
            SdkVersion::OsmosisV0_50_14V30 => include_str!("fixtures/numbers-osmosis.tsv"),
            _ => include_str!("fixtures/numbers-celestia.tsv"),
        };
        assert_eq!(cases.lines().count(), 90);
        for row in cases.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [modern, legacy, expected, operations] = fields.as_slice() else {
                return Err("malformed account-number fixture".into());
            };
            let mut trace = Vec::new();
            let result = next_account_number(sdk, |key| {
                trace.push(format!("get({})", hex::encode(key)));
                match key {
                    [2] => value(modern),
                    b"globalAccountNumber" => value(legacy),
                    _ => Err(hex::FromHexError::InvalidStringLength),
                }
            });
            let actual = match result {
                Ok(allocation) => {
                    trace.push(format!(
                        "set({},{})",
                        hex::encode(allocation.key),
                        hex::encode(allocation.value)
                    ));
                    allocation.number.to_string()
                }
                Err(SequenceError::Read(err)) => return Err(err.into()),
                Err(SequenceError::InvalidNumber | SequenceError::Legacy(_)) => "invalid".into(),
            };
            assert_eq!(actual, *expected, "{sdk:?} {row}");
            assert_eq!(trace.join(","), *operations, "{sdk:?} {row}");
        }
    }
    Ok(())
}

#[test]
fn failed_store_reads_never_initialize_a_counter() {
    for &sdk in SdkVersion::SUPPORTED {
        let mut reads = 0;
        let result = next_account_number(sdk, |_| {
            reads += 1;
            Err("store failed")
        });
        assert!(matches!(result, Err(SequenceError::Read("store failed"))));
        assert_eq!(reads, 1);
    }
    let result = next_account_number(SdkVersion::UpstreamV0_53_9, |key| {
        if key == [2] {
            Ok(None)
        } else {
            Err("legacy read failed")
        }
    });
    assert!(matches!(
        result,
        Err(SequenceError::Read("legacy read failed"))
    ));
}
