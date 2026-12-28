//! Native `BeginRedelegation` timing after partial and final share redemptions.

use cosmos_sdk_store::staking::{
    RedelegationSource as Source, RedelegationTiming as Redelegation, redelegation_timing,
};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn match_go_redelegation_timing_and_parameter_reads() -> Result<(), String> {
    for &version in SdkVersion::SUPPORTED {
        let cases = match version {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => {
                include_str!("fixtures/redelegate-legacy.tsv")
            }
            SdkVersion::UpstreamV0_53_9 => include_str!("fixtures/redelegate-gaia.tsv"),
            _ => include_str!("fixtures/redelegate.tsv"),
        };
        assert_eq!(cases.lines().count(), 6);
        for line in cases.lines() {
            let row = line.split('\t').collect::<Vec<_>>();
            let &[phase, shares, read_expected, time_expected, height_expected] = row.as_slice()
            else {
                return Err(format!("invalid trace {line}"));
            };
            let source = match (phase, shares) {
                ("BOND_STATUS_UNBONDED", "2") => Source::Removed,
                ("BOND_STATUS_UNBONDED", _) => Source::Unbonded,
                ("BOND_STATUS_UNBONDING", _) => Source::Unbonding {
                    time: "2024-07-03T09:46:40.000000024Z",
                    height: 7,
                },
                ("BOND_STATUS_BONDED", _) => Source::Bonded,
                _ => return Err(format!("unknown trace {line}")),
            };
            let mut read = false;
            let result = redelegation_timing(
                version,
                source,
                || {
                    read = true;
                    Ok::<_, String>(4)
                },
                |hours| {
                    assert_eq!(hours, 4);
                    ("2024-07-03T13:46:40.000000005Z", 42)
                },
            )?;
            let (time, height) = match result {
                Redelegation::Queue { time, height } => (time, height),
                Redelegation::Immediate => ("0001-01-01T00:00:00Z", 0),
                Redelegation::MissingValidator => ("missing", 0),
                Redelegation::UnknownStatus => return Err(format!("unexpected status {line}")),
            };
            assert_eq!(read_expected, read.to_string(), "{version} {line}");
            assert_eq!(time_expected, time, "{version} {line}");
            assert_eq!(height_expected, height.to_string(), "{version} {line}");
        }
    }
    Ok(())
}

#[test]
fn duration_errors_precede_even_an_unknown_status_on_modern_releases() {
    for &version in SdkVersion::SUPPORTED {
        let result = redelegation_timing(
            version,
            Source::UnknownStatus,
            || Err::<(), _>("parameter read failed"),
            |()| ((), 0),
        );
        if version == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            assert_eq!(result, Ok(Redelegation::UnknownStatus));
        } else {
            assert_eq!(result, Err("parameter read failed"));
        }
    }
}
