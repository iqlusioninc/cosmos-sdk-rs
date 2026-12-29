//! Compare `MsgEditValidator` with the pinned Go message servers and their
//! metered parameter reads. Each validator has one token as its minimum
//! and one hundred tokens in total. Its own commission limits allow 100%.

use cosmos_sdk_coins::staking::{
    Description, MinimumError, ValidatorEdit, commission_below_minimum,
};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn run(sdk: SdkVersion, line: &str) -> Result<()> {
    let row: Vec<_> = line.split('\t').collect();
    let [name, rate, minimum, reads, space, code, message] = row.as_slice() else {
        return Err(line.into());
    };
    let desc = Description {
        moniker: if *name == "empty" { "" } else { "updated" },
        ..Description::default()
    };
    let min_self = if *minimum == "-2" {
        None
    } else {
        Some(minimum.parse::<Int>()?)
    };
    let proposed = if *rate == "-" {
        None
    } else {
        Some(rate.parse::<LegacyDec>()?)
    };
    let mut count = 0;
    let floor = "0.04".parse::<LegacyDec>()?;
    let mut read = || {
        count += 1;
        Ok(floor.clone())
    };
    let fields =
        ValidatorEdit::validate_basic(desc, || Ok(min_self), || Ok(proposed), String::from)
            .and_then(|fields| {
                fields.check_commission(sdk, &mut read, |reason| reason)?;
                Ok(fields)
            });
    let observed = match fields {
        Err(reason) => ("sdk", 18, format!("{reason}: invalid request")),
        Ok(fields) => {
            let too_low = fields
                .rate
                .as_ref()
                .map(|rate| commission_below_minimum(sdk, rate, &mut read))
                .transpose()?
                .flatten();
            if let Some(min) = too_low {
                (
                    "undefined",
                    1,
                    format!("cannot set validator commission to less than minimum rate of {min}"),
                )
            } else {
                match fields.check_minimum(&Int::from_u64(1), &Int::from_u64(100)) {
                    Ok(()) => ("-", 0, "-".to_owned()),
                    Err(e) => ("staking", e.code(), e.to_string()),
                }
            }
        }
    };
    assert_eq!(count, reads.parse::<usize>()?, "{line}");
    assert_eq!(
        observed,
        (*space, code.parse::<u32>()?, (*message).to_owned()),
        "{line}"
    );
    Ok(())
}

#[test]
fn message_validation_order_and_parameter_reads() -> Result<()> {
    let cases = [
        (
            SdkVersion::Celestia(CelestiaSdk::V0_46),
            include_str!("fixtures/edit-legacy.tsv"),
        ),
        (
            SdkVersion::Celestia(CelestiaSdk::V0_50Celestia1_29),
            include_str!("fixtures/edit-25.tsv"),
        ),
        (
            SdkVersion::Celestia(CelestiaSdk::V0_52_12),
            include_str!("fixtures/edit-60.tsv"),
        ),
        (
            SdkVersion::OsmosisV0_50_14V30,
            include_str!("fixtures/edit.tsv"),
        ),
        (
            SdkVersion::UpstreamV0_53_9,
            include_str!("fixtures/edit.tsv"),
        ),
    ];
    for (sdk, rows) in cases {
        assert_eq!(rows.lines().count(), 28);
        for row in rows.lines() {
            run(sdk, row)?;
        }
    }
    Ok(())
}

#[test]
fn field_read_and_parameter_failures_stay_distinct() {
    let desc = Description {
        moniker: "x",
        ..Description::default()
    };
    let failed = ValidatorEdit::validate_basic(
        desc,
        || Err("bad minimum"),
        || Err("bad rate"),
        |reason| reason,
    );
    assert_eq!(failed, Err("bad minimum"));
    let failed = ValidatorEdit::validate_basic(
        desc,
        || Ok(Some(Int::zero())),
        || Err("bad rate"),
        |reason| reason,
    );
    assert_eq!(
        failed,
        Err("minimum self delegation must be a positive integer")
    );
    let edit = ValidatorEdit {
        min_self: Some(Int::from_u64(101)),
        rate: Some(LegacyDec::one()),
    };
    let failure = edit.check_commission(
        SdkVersion::OsmosisV0_50_14V30,
        || Err("read failed".to_owned()),
        |reason| reason,
    );
    assert_eq!(failure, Err("read failed".to_owned()));
    assert_eq!(
        edit.check_minimum(&Int::from_u64(102), &Int::from_u64(100)),
        Err(MinimumError::NotIncreased)
    );
}
