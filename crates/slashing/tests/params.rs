//! Validate parameter errors and the rounded threshold returned by the Go keeper.
#![cfg(feature = "params")]

use cosmos_sdk_math::LegacyDec;
use cosmos_sdk_slashing::params::{Params, minimum_signed};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn decimal(value: &str) -> Result<Option<LegacyDec>> {
    Ok(if value == "-" {
        None
    } else {
        Some(value.parse()?)
    })
}

#[test]
fn signed_fraction_and_parameters_match_go() -> Result<()> {
    for (rows, expected) in [
        (include_str!("fixtures/params.tsv"), 63),
        (include_str!("fixtures/params-nil.tsv"), 4),
    ] {
        let mut count = 0;
        for row in rows.lines() {
            let columns = row.split('\t').collect::<Vec<_>>();
            let [window, minimum, duration, double, down, result] = columns.as_slice() else {
                return Err(format!("invalid slashing fixture row {row}").into());
            };
            let window = window.parse()?;
            let minimum = decimal(minimum)?;
            let double = decimal(double)?;
            let down = decimal(down)?;
            let p = Params {
                signed_blocks_window: window,
                min_signed_per_window: minimum.as_ref(),
                downtime_jail_duration_ns: duration.parse()?,
                slash_fraction_double_sign: double.as_ref(),
                slash_fraction_downtime: down.as_ref(),
            };
            let actual = match p.validate() {
                Ok(()) => {
                    minimum_signed(window, minimum.as_ref().ok_or("missing rate")?)?.to_string()
                }
                Err(error) => error.to_string(),
            };
            assert_eq!(actual, *result, "{row}");
            count += 1;
        }
        assert_eq!(count, expected);
    }
    Ok(())
}
