//! The keeper must stop at the same failed check, before Unbond mutates any state.

use cosmos_sdk_store::staking::{RedelegationCheck, check_redelegation};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn match_go_redelegation_checks_and_reads() -> Result<(), String> {
    for &version in SdkVersion::SUPPORTED {
        let cases = if version == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/redelegation-checks-legacy.tsv")
        } else {
            include_str!("fixtures/redelegation-checks.tsv")
        };
        assert_eq!(cases.lines().count(), 9);
        for row in cases.lines() {
            let mut fields = row.split('\t');
            let name = fields.next().ok_or("missing case")?;
            let code = fields.next().ok_or("missing result")?;
            let expected = fields.next().ok_or("missing order")?;
            assert!(fields.next().is_none());
            let same = name == "self";
            let present = |op| match op {
                "source" => !matches!(name, "missing-source" | "both-absent"),
                "destination" => !matches!(name, "missing-destination" | "both-absent"),
                _ => false,
            };
            let entries = match name {
                "existing" => Some(1),
                "full" | "receiving" => Some(2),
                "over" => Some(3),
                _ => None,
            };
            let mut reads = Vec::new();
            let outcome = check_redelegation(
                version,
                &mut reads,
                ["source", if same { "source" } else { "destination" }],
                |reads, op| {
                    reads.push(op);
                    Ok::<_, String>(present(op).then_some(op))
                },
                |reads| {
                    reads.push("receiving");
                    Ok(name == "receiving")
                },
                |reads| {
                    reads.push("record");
                    Ok(entries.map(|n| ("old record", n)))
                },
                |reads| {
                    reads.push("limit");
                    Ok(2)
                },
            )?;
            let actual = match outcome {
                RedelegationCheck::Rejected(error) => error.code(),
                RedelegationCheck::Allowed {
                    source,
                    destination,
                    existing,
                } => {
                    assert_eq!(source, "source");
                    assert_eq!(destination, "destination");
                    assert_eq!(existing, entries.map(|_| "old record"));
                    0
                }
            };
            assert_eq!(actual.to_string(), code, "{version:?} {name}");
            let order = if reads.is_empty() {
                "-".to_owned()
            } else {
                reads.join(",")
            };
            assert_eq!(order, expected, "{version:?} {name}");
        }
    }
    Ok(())
}

#[test]
fn propagates_storage_errors_before_advancing() {
    let result = check_redelegation(
        SdkVersion::OsmosisV0_50_14V30,
        &mut (),
        [1, 2],
        |(), op| Ok(Some(op)),
        |()| Err("index unavailable"),
        |()| Ok(Some(((), 1))),
        |()| Ok(1),
    );
    assert_eq!(result, Err("index unavailable"));
}
