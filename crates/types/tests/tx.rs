//! x/auth/ante differential tests. Regenerate with conformance/ante/compare.sh.

use cosmos_sdk_types::tx::{Phase, Rules};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

#[test]
fn timeout_and_memo_decorators_match_all_go_versions() -> Result {
    let mut cases = 0;
    for row in include_str!("fixtures/ante.tsv").lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [kind, arg, value, fourth, fifth, sixth] = fields[..] else {
            return Err(row.into());
        };
        cases += 1;
        for &sdk in SdkVersion::SUPPORTED {
            let rules = Rules::for_sdk(sdk);
            if kind == "memo" {
                let bytes = hex::decode(arg)?.len();
                let limit = value.parse()?;
                let mut reads = 0;
                let failure = rules.memo_excess(bytes, || {
                    reads += 1;
                    Ok::<_, std::convert::Infallible>(limit)
                })?;
                let legacy = sdk == SdkVersion::Celestia(CelestiaSdk::V0_46);
                let expected = if legacy { fifth } else { fourth };
                assert_eq!(reads, expected.parse::<usize>()?, "{sdk:?} {row}");
                assert_eq!(failure.is_some(), sixth.parse::<bool>()?, "{sdk:?} {row}");
                continue;
            }
            let phase = match arg {
                "deliver" => Phase::Deliver,
                "check" => Phase::CheckTx,
                "initial" => Phase::InitialCheckTx,
                _ => return Err(row.into()),
            };
            let rejected = match kind {
                "height" => rules
                    .check_height(phase, value.parse()?, fourth.parse()?)
                    .is_err(),
                "timestamp" => {
                    rules.timestamp_expired(phase, (100, 5), (value.parse()?, fourth.parse()?))
                }
                _ => return Err(row.into()),
            };
            let next_height =
                kind == "height" && sdk == SdkVersion::Celestia(CelestiaSdk::V0_53_11);
            let expected = if sdk == SdkVersion::UpstreamV0_53_9 || next_height {
                sixth
            } else {
                fifth
            };
            assert_eq!(rejected, expected.parse::<bool>()?, "{sdk:?} {row}");
        }
    }
    assert_eq!(cases, 144);
    Ok(())
}

#[test]
fn preserve_error_details_and_lazy_parameter_failures() -> Result {
    let rules = Rules::for_sdk(SdkVersion::OsmosisV0_50_14V30);
    assert_eq!(rules.memo_excess(0, || Err("missing params")), Ok(None));
    assert_eq!(
        rules.memo_excess(1, || Err("missing params")),
        Err("missing params")
    );
    let memo = rules
        .memo_excess(3, || Ok::<_, std::convert::Infallible>(2))?
        .ok_or("memo accepted")?;
    assert_eq!(
        memo.to_string(),
        "maximum number of characters is 2 but received 3 characters"
    );
    let expired = rules
        .check_height(Phase::Deliver, -1, 9)
        .err()
        .ok_or("timeout accepted")?;
    assert_eq!(expired.to_string(), "block height: -1, timeout height: 9");
    Ok(())
}
