//! Both staking and distribution are real keepers in conformance/distribution.
use cosmos_sdk_coins::distribution::{WithdrawalError, WithdrawalSource, withdrawal_source};
use cosmos_sdk_version::SdkVersion;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn go_missing_stake_codes_and_read_order() -> Result<()> {
    let mut seen = Vec::new();
    for line in concat!(
        include_str!("fixtures/withdrawal-lookup.tsv"),
        include_str!("fixtures/withdrawal-lookup-upgrade.tsv")
    )
    .lines()
    {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 5);
        let (module, version) = row[0].split_once('@').ok_or("missing SDK tag")?;
        let sdk = SdkVersion::from_module(module, version).ok_or("unknown SDK")?;
        let present: bool = row[1].parse()?;
        let mut reads = vec!["21"];
        let source = withdrawal_source(sdk, present.then_some(()), || {
            reads.push("31");
            Ok::<_, &'static str>(None::<()>)
        })?;
        let err = match source {
            WithdrawalSource::Rejected(err) => err,
            WithdrawalSource::Accrued => {
                reads.push("0a");
                WithdrawalError::EmptyDelegationDistInfo
            }
            WithdrawalSource::Active { .. } => return Err("unexpected delegation".into()),
        };
        assert_eq!(err.codespace(), row[2], "{sdk:?}");
        assert_eq!(err.code().to_string(), row[3], "{sdk:?}");
        assert_eq!(reads.join(","), row[4], "{sdk:?}");
        assert!(!seen.contains(&(sdk, present)));
        seen.push((sdk, present));
    }
    assert_eq!(seen.len(), SdkVersion::SUPPORTED.len() * 2);
    Ok(())
}

#[test]
fn only_a_proven_absence_selects_the_release_fallback() -> Result<()> {
    for &sdk in SdkVersion::SUPPORTED {
        let source = withdrawal_source(sdk, Some("v"), || Ok::<_, &'static str>(Some("d")))?;
        assert_eq!(
            source,
            WithdrawalSource::Active {
                validator: "v",
                delegation: "d",
            }
        );
        let failed = withdrawal_source(sdk, Some("v"), || Err::<Option<()>, _>("incomplete"));
        assert_eq!(failed, Err("incomplete"));
    }
    Ok(())
}
