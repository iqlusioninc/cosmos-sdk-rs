//! Compare contract-local ranges and gas with both wasmd adapters.

use cosmos_sdk_gas::{GasConfig, TransactionGas};
use cosmos_sdk_store::wasmd::{StorageRange, storage_prefix};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn bound(s: &str) -> Result<Option<Vec<u8>>> {
    Ok(if s == "-" {
        None
    } else {
        Some(hex::decode(s)?)
    })
}

fn compare(line: &str) -> Result<()> {
    let fields: Vec<_> = line.split('\t').collect();
    let [size, start, end, reverse, open_gas, expected] = fields.as_slice() else {
        return Err("invalid scan vector".into());
    };
    let prefix = storage_prefix(&vec![0xff; size.parse()?]);
    let mut range = StorageRange::new(&prefix, bound(start)?.as_deref(), bound(end)?.as_deref());
    let reverse = reverse.parse::<bool>()?;
    // Snapshot at iterator construction, including earlier writes and deletes.
    let entries = [
        (b"a".as_slice(), b"one".as_slice()),
        (b"a\0", b"two"),
        (b"b", b"changed"),
        (b"d", b""),
    ];
    let mut state = BTreeMap::from([(vec![4], b"outside".as_slice())]);
    for (k, v) in entries {
        state.insert([&prefix, k].concat(), v);
    }
    let mut gas = TransactionGas::infinite();
    let mut rows = Vec::new();
    for _ in 0..=entries.len() {
        let mut scan = state.range::<[u8], _>((
            std::ops::Bound::Included(range.start()),
            std::ops::Bound::Excluded(range.end().ok_or("unbounded range")?),
        ));
        let row = if reverse {
            scan.next_back()
        } else {
            scan.next()
        };
        let sizes = row.map(|(k, v)| (k.len(), v.len()));
        if rows.is_empty() {
            GasConfig::kv()
                .seek(sizes, |op| gas.consume_store(op))
                .map_err(|_| "open gas")?;
            assert_eq!(gas.consumed(), open_gas.parse::<u64>()?, "{line}");
        }
        let Some((key, value)) = row else { break };
        GasConfig::kv()
            .seek(sizes, |op| gas.consume_store(op))
            .map_err(|_| "step gas")?;
        let local = range.advance(key, reverse).ok_or("invalid key")?;
        rows.push(format!(
            "{}:{}:{}",
            hex::encode(local),
            hex::encode(value),
            gas.consumed()
        ));
    }
    if rows.is_empty() {
        rows.push("-".to_owned());
    }
    assert_eq!(rows.join(","), *expected, "{line}");
    Ok(())
}

#[test]
fn gas_and_rows_match_the_go_cache_and_vm_adapter() -> Result<()> {
    let cases = include_str!("fixtures/scan.tsv");
    assert_eq!(cases.lines().count(), 32);
    for line in cases.lines() {
        compare(line)?;
    }
    Ok(())
}

#[test]
fn bounds_reject_revisited_and_out_of_range_keys() {
    let mut range = StorageRange::new(b"p", Some(b"x"), Some(b"y"));
    assert_eq!(range.advance(b"px", false), Some(b"x".as_slice()));
    assert_eq!(range.advance(b"px", false), None);
    assert_eq!(range.advance(b"py", false), None);
    assert_eq!(range.advance(b"px\0", false), Some(b"x\0".as_slice()));
    let mut range = StorageRange::new(&[0xff], None, None);
    assert_eq!(range.end(), None);
    assert_eq!(range.advance(&[0xff, 9], true), Some([9].as_slice()));
    assert_eq!(range.advance(&[0xff, 9], true), None);
    assert_eq!(range.advance(&[0xfe, 9], true), None);
    let empty = StorageRange::new(b"p", Some(b"y"), Some(b"x"));
    assert_eq!(Some(empty.start()), empty.end());
}
