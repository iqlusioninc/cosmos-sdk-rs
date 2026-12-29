//! Supply totals written by the SDK's `MintCoins` and `BurnCoins`.
use cosmos_sdk_coins::bank::{SupplyChange, supply_write};
use cosmos_sdk_math::Int;
use cosmos_sdk_store::bank::Write;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn match_bank_module_supply() -> Result<(), Box<dyn std::error::Error>> {
    for &version in SdkVersion::SUPPORTED {
        let fixture = if version == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/module-legacy.tsv")
        } else {
            include_str!("fixtures/module.tsv")
        };
        assert_eq!(fixture.lines().count(), 8);
        for row in fixture.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [op, total, amount, expected] = fields.as_slice() else {
                return Err("bad module fixture".into());
            };
            let op = match *op {
                "mint" => SupplyChange::Mint,
                "burn" => SupplyChange::Burn,
                _ => return Err("unknown supply change".into()),
            };
            let total = if total.is_empty() {
                Int::zero()
            } else {
                Int::parse(total)?
            };
            let result = match op.apply(version, "utest", &total, &Int::parse(amount)?) {
                Err(error) => format!("panic:{error}"),
                Ok(new_total) => match supply_write(b"utest", &new_total) {
                    Write::Remove(key) => {
                        assert_eq!(key, b"\x00utest");
                        "remove".to_string()
                    }
                    Write::Set(key, bytes) => {
                        assert_eq!(key, b"\x00utest");
                        format!("set:{}", std::str::from_utf8(&bytes)?)
                    }
                    Write::InsertIfMissing(..) => return Err("conditional supply write".into()),
                },
            };
            assert_eq!(result, *expected, "{version:?} {row}");
        }
    }
    Ok(())
}
