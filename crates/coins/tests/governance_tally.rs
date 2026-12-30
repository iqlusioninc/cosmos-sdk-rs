//! Each vector comes from Keeper.Tally, including the order of stake,
//! parameter and vote operations. No Go toolchain is needed here.

use std::error::Error;

use cosmos_sdk_coins::governance::{
    CountError, Tally, TallyParams, ValidatorPower, defer_vote_removal,
};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

fn record(votes: &mut Tally, power: &LegacyDec, spec: &str) -> Result<(), Box<dyn Error>> {
    let choices = spec
        .split(',')
        .map(|item| {
            let (choice, weight) = item.split_once(':').unwrap_or((item, "1"));
            Ok((choice.parse::<i32>()?, weight))
        })
        .collect::<Result<Vec<_>, std::num::ParseIntError>>()?;
    votes.record(power, choices)?;
    Ok(())
}

fn check(sdk: SdkVersion, line: &str) -> Result<(), Box<dyn Error>> {
    let fields: Vec<_> = line.split('\t').collect();
    let [
        name,
        bonded,
        tokens,
        shares,
        delegated,
        operator,
        delegator,
        fast,
        quorum,
        veto,
        passed,
        burn,
        counts,
        expected,
    ] = fields.as_slice()
    else {
        return Err("invalid tally vector".into());
    };
    let mut votes = Tally::default();
    let mut validator = ValidatorPower::new(tokens.parse()?, shares.parse()?);
    if *delegator != "-" {
        let power = validator.delegate(&delegated.parse()?)?;
        record(&mut votes, &power, delegator)?;
    }
    if *operator != "-" {
        record(&mut votes, &validator.remaining()?, operator)?;
    }
    let count = [*operator, *delegator]
        .into_iter()
        .filter(|s| *s != "-")
        .count();
    let mut order = if defer_vote_removal(sdk) { "D" } else { "d" }.repeat(count);
    let params = TallyParams {
        quorum: "0.4".parse()?,
        threshold: "0.5".parse()?,
        veto_threshold: "0.33".parse()?,
        expedited_threshold: "0.667".parse()?,
        burn_vote_quorum: quorum.parse()?,
        burn_vote_veto: veto.parse()?,
    };
    let bonded: Int = bonded.parse()?;
    let result = votes.decide(
        &mut order,
        sdk,
        fast.parse()?,
        |s| {
            s.push('P');
            Ok(params)
        },
        |s| {
            s.push('B');
            Ok(bonded.clone())
        },
        |error| error,
    )?;
    let actual = votes.counts().map(|n| n.to_string()).join(",");
    assert_eq!(actual, *counts, "{sdk:?} {name}");
    assert_eq!(order, *expected, "{sdk:?} {name}");
    assert_eq!(result.passes, passed.parse::<bool>()?, "{sdk:?} {name}");
    assert_eq!(
        result.burn_deposits,
        burn.parse::<bool>()?,
        "{sdk:?} {name}"
    );
    Ok(())
}

#[test]
fn follows_the_go_tally_for_every_supported_release() -> Result<(), Box<dyn Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let cases = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => include_str!("fixtures/tally-legacy.tsv"),
            SdkVersion::UpstreamV0_53_9 => include_str!("fixtures/tally-gaia.tsv"),
            _ => include_str!("fixtures/tally.tsv"),
        };
        assert_eq!(cases.lines().count(), 24);
        for line in cases.lines() {
            check(sdk, line)?;
        }
    }
    Ok(())
}

#[test]
fn a_failed_ballot_keeps_the_previous_counts_and_participation() -> Result<(), Box<dyn Error>> {
    let mut votes = Tally::default();
    let power = "47".parse()?;
    votes.record(&power, [(2, "1")])?;
    let initial = votes.clone();
    assert_eq!(
        votes.record(&power, [(1, "0.5"), (5, "0.5")]),
        Err(CountError::UnknownChoice(5))
    );
    assert_eq!(votes, initial);
    assert!(matches!(
        votes.record(&power, [(4, "0.5"), (1, "invalid")]),
        Err(CountError::Arithmetic(_))
    ));
    assert_eq!(votes, initial);
    Ok(())
}

#[test]
fn a_keeper_error_stops_the_tally_at_the_first_failed_read() {
    for &sdk in SdkVersion::SUPPORTED {
        let mut order = String::new();
        let result = Tally::default().decide(
            &mut order,
            sdk,
            false,
            |s| {
                s.push('P');
                Err("params")
            },
            |s| {
                s.push('B');
                Err("stake")
            },
            |_| "arithmetic",
        );
        let (expected, error) = if sdk == SdkVersion::UpstreamV0_53_9 {
            ("B", "stake")
        } else {
            ("P", "params")
        };
        assert_eq!(result, Err(error), "{sdk:?}");
        assert_eq!(order, expected, "{sdk:?}");
    }
}
