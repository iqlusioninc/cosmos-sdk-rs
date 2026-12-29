//! Compare the combined transaction and wrapper checks with every Go SDK.
use FeeAmount::{Negative, Nil, Nonnegative};
use cosmos_sdk_types::tx::{BasicError, Fee, FeeAmount, MAX_GAS_WANTED, validate_basic};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

const LEGACY: SdkVersion = SdkVersion::Celestia(CelestiaSdk::V0_46);

#[test]
fn basic_validation_checks_match_the_linked_wrappers() -> Result<(), Box<dyn std::error::Error>> {
    let rows = include_str!("fixtures/basic.tsv");
    assert_eq!(rows.lines().count(), 271);
    for &version in SdkVersion::SUPPORTED {
        for row in rows.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [name, gas, address, count, current, legacy] = fields.as_slice() else {
                return Err(row.into());
            };
            let amounts: &[FeeAmount] = match *name {
                "missing" | "none" => &[],
                "nil" => &[Nil],
                "one" | "zero" => &[Nonnegative],
                "negative" => &[Negative],
                "both" => &[Negative, Nil],
                _ => return Err(row.into()),
            };
            let payer = if *address == "none" { "" } else { address };
            let fee = (*name != "missing").then_some(Fee {
                gas_limit: gas.parse()?,
                amounts: amounts.iter().copied().map(Ok),
                payer,
            });
            let actual = count.parse()?;
            let check = validate_basic(
                fee,
                actual,
                |text| match text {
                    "invalid" => Err("address"),
                    "" => Err("unexpected empty payer"),
                    _ => Ok(()),
                },
                || {
                    Ok(
                        if payer == "other" || (version == LEGACY && payer == "upper") {
                            2
                        } else {
                            1
                        },
                    )
                },
            );
            let outcome = match check {
                Ok(()) => "ok",
                Err(BasicError::MissingFee) => "missing",
                Err(BasicError::InvalidGas(limit)) if limit > MAX_GAS_WANTED => "gas",
                Err(BasicError::NilAmount) => "nil",
                Err(BasicError::NegativeAmount) => "negative",
                Err(BasicError::InvalidPayer("address")) => "address",
                Err(BasicError::NoSignatures) => "unsigned",
                Err(BasicError::WrongCount {
                    expected: 1,
                    actual: n,
                }) if n == actual => "expected1",
                Err(BasicError::WrongCount {
                    expected: 2,
                    actual: n,
                }) if n == actual => "expected2",
                Err(_) => return Err(row.into()),
            };
            let expected = if version == LEGACY { *legacy } else { *current };
            assert_eq!(outcome, expected, "{version:?} {row}");
        }
    }
    Ok(())
}

#[test]
fn amounts_are_lazy_and_signers_are_resolved_last() {
    let fee = |gas_limit| Fee {
        gas_limit,
        payer: "other",
        amounts: [Ok(Nil), Err("amount")],
    };
    let fail = || Err("message");
    let invalid = MAX_GAS_WANTED + 1;
    let got = validate_basic(Some(fee(invalid)), 0, |_| Err("payer"), fail);
    assert_eq!(got, Err(BasicError::InvalidGas(invalid)));
    let got = validate_basic(Some(fee(1)), 0, |_| Err("payer"), fail);
    assert_eq!(got, Err(BasicError::Decode("amount")));
    let fee = Fee {
        gas_limit: 1,
        payer: "",
        amounts: [],
    };
    let got = validate_basic(Some(fee), 1, |_| Err("payer"), fail);
    assert_eq!(got, Err(BasicError::Decode("message")));
}
