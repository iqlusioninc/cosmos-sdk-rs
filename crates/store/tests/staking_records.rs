//! Compare the order of primary and secondary staking writes with each Go keeper.

use cosmos_sdk_store::{length_prefixed, staking};

#[test]
fn record_indexes_match_go_on_set_and_remove() -> Result<(), Box<dyn std::error::Error>> {
    let cases = include_str!("fixtures/staking-records.tsv");
    assert_eq!(cases.lines().count(), 4);
    for line in cases.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let &[del, src, dst, expected] = fields.as_slice() else {
            return Err("malformed record trace".into());
        };
        let del = length_prefixed(&vec![1; del.parse()?])?;
        let src = length_prefixed(&vec![2; src.parse()?])?;
        let dst = length_prefixed(&vec![3; dst.parse()?])?;
        let unbond = staking::unbonding_keys(&del, &src);
        let redelegate = staking::redelegation_keys(&del, &src, &dst);
        let mut trace = Vec::new();
        let writes = unbond
            .clone()
            .into_writes(vec![42])
            .chain(redelegate.clone().into_writes(vec![43]));
        for (key, value) in writes {
            match key.first() {
                Some(&staking::UNBONDING_DELEGATION) => assert_eq!(value, [42]),
                Some(&staking::REDELEGATION) => assert_eq!(value, [43]),
                _ => assert_eq!(value, Vec::<u8>::new()),
            }
            trace.push(format!("set:{}", hex::encode(key)));
        }
        for key in unbond.into_keys().chain(redelegate.into_keys()) {
            trace.push(format!("del:{}", hex::encode(key)));
        }
        assert_eq!(trace.join(","), expected);
    }
    Ok(())
}

#[test]
fn delegation_operations_match_each_layout() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_version::{SdkVersion, StoreLayout};

    for &version in SdkVersion::SUPPORTED {
        let cases = match version.store_layout() {
            StoreLayout::Legacy => include_str!("fixtures/delegations-legacy.tsv"),
            StoreLayout::Collections => include_str!("fixtures/delegations.tsv"),
        };
        assert_eq!(cases.lines().count(), 4);
        for row in cases.lines() {
            let fields = row.split('\t').collect::<Vec<_>>();
            let &[del, op, expected] = fields.as_slice() else {
                return Err("malformed delegation trace".into());
            };
            let owner = length_prefixed(&vec![1; del.parse()?])?;
            let validator = length_prefixed(&vec![2; op.parse()?])?;
            let keys = staking::delegation_keys(version.store_layout(), &owner, &validator);
            let mut trace = Vec::new();
            for (key, value) in keys.clone().into_writes(vec![42]) {
                if key == keys.primary {
                    assert_eq!(value, [42]);
                } else {
                    assert_eq!(value, Vec::<u8>::new());
                }
                trace.push(format!("set:{}", hex::encode(key)));
            }
            for key in keys.into_keys() {
                trace.push(format!("del:{}", hex::encode(key)));
            }
            assert_eq!(trace.join(","), expected, "{version:?}");
        }
    }
    Ok(())
}
