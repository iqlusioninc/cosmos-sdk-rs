//! SDK stake grant metering and limit decisions against the Go keeper.
use cosmos_sdk_coins::staking::{StakeUpdate, ValidatorPolicy};
use cosmos_sdk_math::Int;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::error::Error;

#[test]
fn matches_go_stake_grant_accept() -> Result<(), Box<dyn Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let cases = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => {
                include_str!("fixtures/stake-authorization-legacy.tsv")
            }
            _ => include_str!("fixtures/stake-authorization.tsv"),
        };
        check(sdk, cases)?;
    }
    Ok(())
}

fn check(sdk: SdkVersion, cases: &str) -> Result<(), Box<dyn Error>> {
    assert_eq!(cases.lines().count(), 50);
    for row in cases.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [kind, addresses, denom, limit, expected, gas] = fields.as_slice() else {
            return Err("bad stake authorization fixture".into());
        };
        let members: Vec<_> = addresses.split_terminator(',').map(str::to_owned).collect();
        let policy = match *kind {
            "allow" => ValidatorPolicy::Allow(&members),
            "deny" => ValidatorPolicy::Deny(&members),
            _ => return Err("bad policy".into()),
        };
        let mut spent = 0_u64;
        let allowed = policy.permits("candidate", |n| {
            spent += n;
            Ok::<_, &str>(())
        })?;
        assert_eq!(spent, gas.parse::<u64>()?, "{row}");
        let result = if allowed {
            let max = if limit.is_empty() {
                None
            } else {
                Some(Int::parse(limit)?)
            };
            match StakeUpdate::spend(
                sdk,
                max.as_ref().map(|n| (*denom, n)),
                ("uatom", &Int::from_u64(8)),
            ) {
                Ok(StakeUpdate::Unlimited) => "rewrite".into(),
                Ok(StakeUpdate::Delete) => "delete".into(),
                Ok(StakeUpdate::Remaining(value)) => format!("{value}{denom}"),
                Err(e) => e.to_string(),
            }
        } else {
            "denied".into()
        };
        assert_eq!(&result, expected, "{row}");
    }
    Ok(())
}

#[test]
fn stake_grants_charge_before_each_comparison_and_stop_at_the_first_match() {
    let addresses = ["a".to_owned(), "b".to_owned(), "b".to_owned()];
    for policy in [
        ValidatorPolicy::Allow(&addresses),
        ValidatorPolicy::Deny(&addresses),
    ] {
        let mut gas = 10_u64;
        let decision = policy.permits("b", |charge| {
            gas = gas.checked_sub(charge).ok_or("out of gas")?;
            Ok(())
        });
        assert_eq!(decision, Err("out of gas"));
        assert_eq!(gas, 0);
    }
}
