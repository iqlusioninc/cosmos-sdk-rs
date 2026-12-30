//! Each vector comes from Keeper.Tally, including the order of stake,
//! parameter and vote operations. No Go toolchain is needed here.

use std::error::Error;

use cosmos_sdk_coins::governance::{
    CountError, Tally, TallyParams, ValidatorPower, VoteCounter, defer_vote_removal,
};
use cosmos_sdk_math::Int;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

fn choices(spec: &str) -> Result<Vec<(i32, &str)>, std::num::ParseIntError> {
    spec.split(',')
        .map(|item| {
            let (choice, weight) = item.split_once(':').unwrap_or((item, "1"));
            Ok((choice.parse::<i32>()?, weight))
        })
        .collect()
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
    let mut counter = VoteCounter::new(
        [("operator".into(), validator.clone())],
        |o: &(i32, &str)| (o.0, o.1),
    );
    if *delegator != "-" {
        let shares = delegated.parse()?;
        let ballot = choices(delegator)?;
        counter.record_delegation("operator", &shares, &ballot)?;
        votes.record(&validator.delegate(&shares)?, ballot)?;
    }
    if *operator != "-" {
        let ballot = choices(operator)?;
        votes.record(&validator.remaining()?, ballot.iter().copied())?;
        counter.record_validator("operator", ballot);
    }
    assert_eq!(counter.finish()?, votes, "{name}");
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

#[test]
fn delegations_override_only_their_share_of_a_bonded_validator() -> Result<(), Box<dyn Error>> {
    let validators = [
        (
            "a".to_owned(),
            ValidatorPower::new("100".parse()?, "200".parse()?),
        ),
        (
            "b".to_owned(),
            ValidatorPower::new("75".parse()?, "75".parse()?),
        ),
        (
            "c".to_owned(),
            ValidatorPower::new("60".parse()?, "60".parse()?),
        ),
    ];
    let mut counter = VoteCounter::new(validators, |o: &(i32, &str)| (o.0, o.1));
    // A validator can vote before its delegators. Their power still comes off first.
    counter.record_validator("a", choices("3")?);
    let ballot = choices("1:0.8,2:0.2")?;
    for (validator, shares) in [("a", "80"), ("b", "25"), ("c", "10"), ("unbonded", "6")] {
        counter.record_delegation(validator, &shares.parse()?, &ballot)?;
    }
    // Self-delegation is counted once. A nonvoting validator contributes
    // just the delegations that cast ballots.
    counter.record_delegation("b", &"5".parse()?, &choices("4")?)?;
    counter.record_validator("b", choices("4")?);
    counter.record_validator("unbonded", choices("3")?);
    let tally = counter.finish()?;
    assert_eq!(
        tally.counts().map(|n| n.to_string()),
        ["60", "15", "60", "50"]
    );
    Ok(())
}

#[test]
fn a_rejected_vote_does_not_reduce_validator_power() -> Result<(), Box<dyn Error>> {
    let validator = ValidatorPower::new("85".parse()?, "100".parse()?);
    let mut counter = VoteCounter::new([("a".into(), validator)], |o: &(i32, &str)| (o.0, o.1));
    counter.record_validator("a", choices("1")?);
    assert_eq!(
        counter.record_delegation("a", &"20".parse()?, &choices("3:0.5,7:0.5")?),
        Err(CountError::UnknownChoice(7))
    );
    assert_eq!(
        counter.finish()?.counts().map(|n| n.to_string()),
        ["85", "0", "0", "0"]
    );
    Ok(())
}
