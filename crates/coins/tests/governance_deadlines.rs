//! Keeper effects when a governance deadline is reached.

use cosmos_sdk_coins::governance::{Decision, DepositDisposition, VotingOutcome};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn a_failed_expedited_vote_defers_even_a_veto_burn() {
    for &version in SdkVersion::SUPPORTED {
        let legacy = version == SdkVersion::Celestia(CelestiaSdk::V0_46);
        let decision = Decision {
            passes: false,
            burn_deposits: true,
        };
        let result = decision.settle(version, true);
        if legacy {
            assert_eq!(result.outcome, VotingOutcome::Reject);
            assert_eq!(result.deposits, DepositDisposition::Burn);
        } else {
            assert_eq!(result.outcome, VotingOutcome::Extend);
            assert_eq!(result.deposits, DepositDisposition::Retain);
        }
        let regular = decision.settle(version, false);
        assert_eq!(regular.outcome, VotingOutcome::Reject);
        assert_eq!(regular.deposits, DepositDisposition::Burn);
    }
}

#[test]
fn legacy_deposit_expiry_always_refunds() {
    for &version in SdkVersion::SUPPORTED {
        assert_eq!(
            DepositDisposition::inactive(version, false),
            DepositDisposition::Refund
        );
        let burn = DepositDisposition::inactive(version, true);
        assert_eq!(
            burn == DepositDisposition::Burn,
            version != SdkVersion::Celestia(CelestiaSdk::V0_46)
        );
    }
}

#[test]
fn keeper_deadlines_match_every_go_release() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_coins::governance::{Tally, TallyParams};
    for &sdk in SdkVersion::SUPPORTED {
        let legacy = sdk == SdkVersion::Celestia(CelestiaSdk::V0_46);
        let cases = if legacy {
            include_str!("fixtures/deadlines-legacy.tsv")
        } else {
            include_str!("fixtures/deadlines.tsv")
        };
        assert_eq!(cases.lines().count(), if legacy { 10 } else { 20 });
        for line in cases.lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let [fast, burn, ballot, status, effect] = fields.as_slice() else {
                return Err("unexpected deadline vector".into());
            };
            let burn = burn.parse()?;
            let expedited = fast.parse()?;
            let (actual, disposition) = if *ballot == "deposit" {
                (0, DepositDisposition::inactive(sdk, burn))
            } else {
                let mut tally = Tally::default();
                if *ballot != "-" {
                    tally.record(&"100".parse()?, [(ballot.parse()?, "1")])?;
                }
                let params = TallyParams {
                    quorum: "0.4".parse()?,
                    threshold: "0.5".parse()?,
                    veto_threshold: "0.33".parse()?,
                    expedited_threshold: "0.667".parse()?,
                    burn_vote_quorum: burn,
                    burn_vote_veto: burn,
                };
                let decision = tally.decide(
                    &mut (),
                    sdk,
                    expedited,
                    |()| Ok(params),
                    |()| "100".parse(),
                    |err| err,
                )?;
                let result = decision.settle(sdk, expedited);
                let status = match result.outcome {
                    VotingOutcome::Execute => 3,
                    VotingOutcome::Reject => 4,
                    VotingOutcome::Extend => 2,
                };
                (status, result.deposits)
            };
            let movement = match disposition {
                DepositDisposition::Refund => "refund",
                DepositDisposition::Burn => "burn",
                DepositDisposition::Retain => "retain",
            };
            assert_eq!(actual, status.parse::<i32>()?, "{sdk:?} {line}");
            assert_eq!(movement, *effect, "{sdk:?} {line}");
        }
    }
    Ok(())
}
