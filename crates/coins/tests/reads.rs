//! Compare native bank lookups and a full account scan with the Go keepers.

use cosmos_sdk_coins::bank::{BalanceCodec, canonical_amount, get_balance, get_supply};
use cosmos_sdk_gas::{GasConfig, MeteredCursor, TransactionGas};
use cosmos_sdk_version::SdkVersion;
use std::collections::BTreeMap;

type Rows = BTreeMap<Vec<u8>, Vec<u8>>;

fn state(owner: &[u8], n: usize) -> Rows {
    let mut rows = Rows::new();
    let prefix = [&[2][..], owner].concat();
    rows.insert(b"\x58utest".to_vec(), b"-3".to_vec());
    if n > 0 {
        rows.insert(b"\x00utest".to_vec(), b"103".to_vec());
    }
    for (denom, raw) in [
        (&b"utest"[..], &b"7"[..]),
        (b"uabc", b"\x0a\x04uabc\x12\x0241"),
        (b"uzzzz", b"100000"),
    ]
    .into_iter()
    .take(n)
    {
        rows.insert([prefix.as_slice(), denom].concat(), raw.to_vec());
    }
    rows
}

fn all(rows: &Rows, prefix: &[u8], meter: &mut TransactionGas) -> Result<String, String> {
    let mut entries = rows.iter().filter(|(k, _)| k.starts_with(prefix));
    let mut charge = |op| meter.consume_store(op).map_err(|e| format!("{e:?}"));
    let mut scan = MeteredCursor::open(GasConfig::kv(), entries.next(), &mut charge)?;
    let mut result = Vec::new();
    while let Some((key, value)) = scan.current() {
        let denom = std::str::from_utf8(&key[prefix.len()..]).map_err(|e| e.to_string())?;
        let amount = BalanceCodec::Compatible
            .decode(value)
            .map_err(|e| e.to_string())?;
        result.push(format!("{amount}{denom}"));
        scan.advance(&mut charge, |_| Ok(entries.next()))?;
    }
    Ok(result.join(","))
}

#[test]
fn raw_balance_supply_and_all_balances_match_go() -> Result<(), Box<dyn std::error::Error>> {
    let mut profiles = std::collections::HashSet::new();
    let mut count = 0;
    for line in include_str!("fixtures/reads.tsv").lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [
            version,
            size,
            n,
            balance,
            balance_gas,
            supply,
            supply_gas,
            all_coins,
            all_gas,
        ] = fields.as_slice()
        else {
            return Err("bad native bank fixture".into());
        };
        let (path, tag) = version.split_once('@').ok_or("missing tag")?;
        profiles.insert(SdkVersion::from_module(path, tag).ok_or("unexpected SDK")?);
        let size = size.parse::<u8>()?;
        let owner = [vec![size], vec![7; usize::from(size)]].concat();
        let rows = state(&owner, n.parse()?);
        let get = |meter: &mut TransactionGas, k: &[u8]| {
            GasConfig::kv().read(
                k.len(),
                || Ok(rows.get(k).cloned()),
                |charge| meter.consume_store(charge).map_err(|e| format!("{e:?}")),
            )
        };
        let mut meter = TransactionGas::new(balance_gas.parse()?);
        let actual = get_balance(
            &owner,
            b"utest",
            |k| get(&mut meter, k),
            |b| {
                BalanceCodec::Compatible
                    .decode(b)
                    .map_err(|e| e.to_string())
            },
        )?;
        assert_eq!(actual.to_string(), *balance);
        assert_eq!(meter.consumed(), balance_gas.parse::<u64>()?);
        let mut meter = TransactionGas::new(supply_gas.parse()?);
        let actual = get_supply(
            b"utest",
            |k| get(&mut meter, k),
            |b| canonical_amount(b).map_err(|e| e.to_string()),
        )?;
        assert_eq!(actual.to_string(), *supply);
        assert_eq!(meter.consumed(), supply_gas.parse::<u64>()?);
        let mut meter = TransactionGas::new(all_gas.parse()?);
        let prefix = [&[2][..], owner.as_slice()].concat();
        assert_eq!(all(&rows, &prefix, &mut meter)?, *all_coins);
        assert_eq!(meter.consumed(), all_gas.parse::<u64>()?);
        count += 1;
    }
    assert_eq!(profiles.len(), 3);
    assert_eq!(count, 24);
    Ok(())
}

#[test]
fn a_failed_or_malformed_read_never_returns_zero() {
    let malformed = get_balance(
        b"\x01a",
        b"atom",
        |_| Ok(Some(Vec::new())),
        |_| Err("decode"),
    );
    assert_eq!(malformed, Err("decode"));
    let missing_proof = get_supply(b"atom", |_| Err("read"), |_| Err("decode"));
    assert_eq!(missing_proof, Err("read"));
}
