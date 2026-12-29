//! Go's keeper sees a registered owner after all creation checks. Each
//! successful prefix must end there with exactly one commission read.

use cosmos_sdk_coins::staking::{CreationError, Description, InitialRates, ValidatorCreation};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn wire(input: &str) -> Result<String> {
    if input == "-" {
        return Ok(String::new());
    }
    Ok(String::from_utf8(LegacyDec::from_str_go(input)?.marshal())?)
}

fn compare(sdk: SdkVersion, line: &str) -> Result<()> {
    let row: Vec<_> = line.split('\t').collect();
    let [
        kind,
        rate,
        max,
        change,
        value,
        minimum,
        expected_reads,
        space,
        code,
        message,
    ] = row.as_slice()
    else {
        return Err(line.into());
    };
    let amount = Int::parse(value)?;
    let desc = match *kind {
        "description" => Description::default(),
        "identity" => Description {
            identity: "operator",
            ..Default::default()
        },
        _ => Description {
            moniker: "example",
            ..Default::default()
        },
    };
    let rates: InitialRates<&str> = InitialRates {
        rate: &wire(rate)?,
        max_rate: &wire(max)?,
        max_change_rate: &wire(change)?,
    };
    let mut reads = 0;
    let outcome = ValidatorCreation::validate_basic(
        *kind != "key",
        (*kind != "denom").then_some(&amount),
        desc,
        rates,
        if *minimum == "-2" { "" } else { minimum },
    )
    .and_then(|request| {
        request.check_commission(
            sdk,
            || {
                reads += 1;
                Ok(LegacyDec::from_percent(4))
            },
            std::convert::identity,
        )
    });
    assert_eq!(reads, expected_reads.parse::<u8>()?, "{line}");
    let expected = (*space, code.parse::<u32>()?);
    match outcome {
        Ok(()) => assert_eq!(expected, ("staking", 4), "{line}"),
        Err(CreationError::NilNumber) => assert_eq!(expected, ("panic", 0), "{line}"),
        Err(error) => {
            assert_eq!(error.abci(), Some(expected), "{line}");
            assert_eq!(error.to_string(), *message, "{line}");
        }
    }
    Ok(())
}

#[test]
fn creation_checks_and_parameter_reads_match_the_keeper() -> Result<()> {
    use CelestiaSdk::{
        V0_46, V0_50Celestia1_29, V0_50Celestia1_31, V0_51_8, V0_52_1, V0_52_6, V0_52_8, V0_52_12,
    };
    use SdkVersion::{Celestia, OsmosisV0_50_14V30, UpstreamV0_53_9};
    let cap25 = include_str!("fixtures/create-25.tsv");
    let cap60 = include_str!("fixtures/create-60.tsv");
    let uncapped = include_str!("fixtures/create.tsv");
    for (sdk, rows) in [
        (Celestia(V0_46), include_str!("fixtures/create-legacy.tsv")),
        (Celestia(V0_50Celestia1_29), cap25),
        (Celestia(V0_50Celestia1_31), cap25),
        (Celestia(V0_51_8), cap25),
        (Celestia(V0_52_1), cap60),
        (Celestia(V0_52_6), cap60),
        (Celestia(V0_52_8), cap60),
        (Celestia(V0_52_12), cap60),
        (Celestia(CelestiaSdk::V0_53_11), cap60),
        (OsmosisV0_50_14V30, uncapped),
        (UpstreamV0_53_9, uncapped),
    ] {
        assert_eq!(rows.lines().count(), 43);
        for row in rows.lines() {
            compare(sdk, row)?;
        }
    }
    Ok(())
}

#[test]
fn keep_storage_errors_separate_from_invalid_requests() -> Result<()> {
    let request = ValidatorCreation::validate_basic(
        true,
        Some(&Int::one()),
        Description {
            moniker: "validator",
            ..Default::default()
        },
        InitialRates {
            rate: "1",
            max_rate: "10",
            max_change_rate: "0",
        },
        "1",
    )?;
    let mut reads = 0;
    let result = request.check_commission(
        SdkVersion::Celestia(CelestiaSdk::V0_46),
        || {
            reads += 1;
            if reads == 1 {
                Ok(LegacyDec::one())
            } else {
                Err("missing read")
            }
        },
        |_| "invalid request",
    );
    assert_eq!(result, Err("missing read"));
    assert_eq!(reads, 2);
    Ok(())
}

#[test]
fn malformed_wire_numbers_are_decode_errors() {
    let rates = InitialRates {
        rate: "1",
        max_rate: "10",
        max_change_rate: "0",
    };
    for (input, minimum) in [
        (
            InitialRates {
                rate: "broken",
                ..rates
            },
            "1",
        ),
        (
            InitialRates {
                max_rate: "broken",
                ..rates
            },
            "1",
        ),
        (
            InitialRates {
                max_change_rate: "broken",
                ..rates
            },
            "1",
        ),
        (rates, "broken"),
    ] {
        let result = ValidatorCreation::validate_basic(
            true,
            Some(&Int::one()),
            Description {
                moniker: "operator",
                ..Default::default()
            },
            input,
            minimum,
        );
        assert!(matches!(result, Err(CreationError::Number(_))));
    }
}
