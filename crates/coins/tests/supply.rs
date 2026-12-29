//! Compare the amount exposed by the gRPC supply route with the raw
//! bank keeper, including read order and missing keys.

use cosmos_sdk_coins::bank::{SupplyField, supply_of};
use cosmos_sdk_math::{Int, MathError};
use cosmos_sdk_version::SdkVersion;

fn integer(field: &str) -> Result<Option<Int>, MathError> {
    if field.is_empty() {
        return Ok(None);
    }
    Int::parse(field).map(Some)
}

#[test]
fn supply_queries_follow_the_go_keeper() -> Result<(), Box<dyn std::error::Error>> {
    let mut rows = 0;
    for row in include_str!("fixtures/supply.tsv").lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [version, total, offset, raw, expected] = fields.as_slice() else {
            return Err("invalid bank supply fixture".into());
        };
        let (module, tag) = version.split_once('@').ok_or("missing SDK tag")?;
        let sdk = SdkVersion::from_module(module, tag).ok_or("unknown SDK")?;
        let mut reads = Vec::new();
        let result = supply_of(
            sdk,
            b"utest",
            |field, key| {
                reads.push(field);
                match field {
                    SupplyField::Total => {
                        assert_eq!(key, b"\x00utest");
                        integer(total)
                    }
                    SupplyField::Offset => {
                        assert_eq!(key, b"\x58utest");
                        integer(offset)
                    }
                }
            },
            std::convert::identity,
        )?;
        assert_eq!(integer(total)?.unwrap_or_else(Int::zero).to_string(), *raw);
        assert_eq!(result.to_string(), *expected, "{row}");
        if sdk == SdkVersion::OsmosisV0_50_14V30 {
            assert_eq!(reads, [SupplyField::Total, SupplyField::Offset]);
        } else {
            assert_eq!(reads, [SupplyField::Total]);
        }
        rows += 1;
    }
    assert_eq!(rows, 27);
    Ok(())
}

#[test]
fn read_errors_and_overflow_do_not_fall_back_to_raw_supply() -> Result<(), MathError> {
    let max = Int::parse(
        "115792089237316195423570985008687907853269984665640564039457584007913129639935",
    )?;
    let sdk = SdkVersion::OsmosisV0_50_14V30;
    for missing in [SupplyField::Total, SupplyField::Offset] {
        let result = supply_of(
            sdk,
            b"utest",
            |field, _| {
                if field == missing {
                    Err("unavailable")
                } else {
                    assert_eq!(field, SupplyField::Total);
                    Ok(Some(max.clone()))
                }
            },
            |_| "math",
        );
        assert_eq!(result, Err("unavailable"));
    }
    let result = supply_of(
        sdk,
        b"utest",
        |field, _| {
            Ok(Some(match field {
                SupplyField::Total => max.clone(),
                SupplyField::Offset => Int::from_u64(1),
            }))
        },
        std::convert::identity,
    );
    assert_eq!(result, Err(MathError::IntOverflow));
    Ok(())
}
