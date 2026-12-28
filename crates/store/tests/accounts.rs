//! Order and outcome of the x/auth primary and account-number index writes.
use std::collections::BTreeSet;
use std::error::Error;

use cosmos_sdk_store::auth::{Write, account_writes, removal_keys};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

const ADDRESS: [u8; 20] = [7; 20];

fn compare(sdk: SdkVersion, row: &str) -> Result<(), Box<dyn Error>> {
    let fields: Vec<_> = row.split('\t').collect();
    let [action, old, number, occupied, result, trace] = fields.as_slice() else {
        return Err("bad account index fixture".into());
    };
    let old = (*old != "-1").then(|| old.parse::<u64>()).transpose()?;
    let number = number.parse()?;
    let mut index = BTreeSet::new();
    if occupied.parse::<bool>()? {
        index.insert([b"accountNumber".as_slice(), &u64::to_be_bytes(number)].concat());
    }
    let mut calls = vec![];
    let read = |key: &[u8]| -> Result<_, &str> {
        calls.push(format!("get({})", hex::encode(key)));
        Ok(old)
    };
    let mut outcome = "ok";
    let writes = match *action {
        "set" => account_writes(sdk, ADDRESS.to_vec(), number, b"account".to_vec(), read)?,
        "remove" => {
            if let Some(keys) = removal_keys(sdk, &ADDRESS, number, read)? {
                keys.map(Write::Remove).into()
            } else {
                outcome = "absent";
                Vec::new()
            }
        }
        _ => return Err("bad account operation".into()),
    };
    for write in writes {
        match write {
            Write::Remove(key) => {
                calls.push(format!("del({})", hex::encode(&key)));
                index.remove(&key);
            }
            Write::Insert(key, value) => {
                let encoded = hex::encode(&key);
                calls.push(format!("has({encoded})"));
                if index.contains(&key) {
                    outcome = "conflict";
                    break;
                }
                calls.push(format!("set({encoded},{})", hex::encode(value)));
            }
            Write::Set(key, value) => {
                let encoded = if value == b"account" {
                    "account".to_owned()
                } else {
                    hex::encode(value)
                };
                calls.push(format!("set({},{encoded})", hex::encode(key)));
            }
        }
    }
    assert_eq!(outcome, *result, "{sdk:?} {row}");
    assert_eq!(calls.join(","), *trace, "{sdk:?} {row}");
    Ok(())
}

#[test]
fn account_index_operations_match_go() -> Result<(), Box<dyn Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let cases = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => include_str!("fixtures/indexes-legacy.tsv"),
            _ => include_str!("fixtures/indexes-celestia.tsv"),
        };
        assert_eq!(cases.lines().count(), 36);
        for row in cases.lines() {
            compare(sdk, row)?;
        }
    }
    Ok(())
}

#[test]
fn a_failed_lookup_never_removes_or_replaces_an_unknown_record() {
    let sdk = SdkVersion::UpstreamV0_53_9;
    let failed = |_: &[u8]| Err("read failed");
    assert_eq!(
        account_writes(sdk, ADDRESS.to_vec(), 3, vec![7], failed),
        Err("read failed")
    );
    assert_eq!(removal_keys(sdk, &ADDRESS, 3, failed), Err("read failed"));
}
