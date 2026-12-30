//! The modern keepers cancel an active proposal, refund its depositors
//! individually, then route the accumulated charges in one transfer.

use cosmos_sdk_coins::{
    CoinTotals,
    governance::{CancelError, ChargeDestination, cancellation_payment, check_cancellation},
};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type CaseResult<T> = Result<T, Box<dyn std::error::Error>>;

const SIGNER: &str = "cosmos1zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3pahzj0";
const ID: u64 = 0x0102_0304_0506_0708;

fn transfer(log: &mut Vec<String>, kind: &str, totals: CoinTotals) {
    let coins: Vec<_> = totals
        .into_iter()
        .map(|(denom, n)| format!("{n}{denom}"))
        .collect();
    if !coins.is_empty() {
        log.push(format!("{kind}:{}", coins.join(",")));
    }
}

fn bank_calls(rate: &str, route: &str) -> CaseResult<String> {
    let rate = LegacyDec::from_str_go(rate)?;
    let mut charges = CoinTotals::default();
    let mut log = Vec::new();
    for (account, stake, usdc) in [("first", 11, 27), ("second", 13, 1)] {
        let mut refunds = CoinTotals::default();
        for (denom, n) in [("stake", stake), ("usdc", usdc)] {
            let payment = cancellation_payment(&Int::from_i64(n), &rate)?;
            refunds.add(denom.into(), payment.refund)?;
            charges.add(denom.into(), payment.charge)?;
        }
        transfer(&mut log, account, refunds);
    }
    let dest = match route {
        "burn" => "",
        "pool" => "distribution",
        "send" => "recipient",
        _ => return Err("unexpected route".into()),
    };
    let op = match ChargeDestination::resolve(dest, "distribution") {
        ChargeDestination::Burn => "burn",
        ChargeDestination::CommunityPool => "pool",
        ChargeDestination::Account(addr) => {
            assert_eq!(addr, "recipient");
            "send"
        }
    };
    transfer(&mut log, op, charges);
    Ok(log.join(";"))
}

fn validate(proposer: &str, stage: &str) -> CaseResult<Option<CancelError>> {
    let owner = match proposer {
        "owner" => SIGNER,
        "missing" => "",
        "other" => "other",
        _ => return Err("proposer".into()),
    };
    let (status, end) = match stage {
        "deposit" => (1, None),
        "voting" => (2, Some((12, 31))),
        "at" => (2, Some((12, 30))),
        "after" => (2, Some((12, 29))),
        "closed" => (4, Some((12, 29))),
        _ => return Err("stage".into()),
    };
    Ok(check_cancellation(owner, SIGNER, status, end, (12, 30)).err())
}

#[test]
fn keeper_cancellation_order_and_rounding() -> CaseResult<()> {
    let cases = include_str!("fixtures/cancel.tsv");
    assert_eq!(cases.lines().count(), 66);
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [proposer, stage, rate, route, code, reason, effects] = fields[..] else {
            return Err(format!("malformed cancellation row {line}").into());
        };
        if let Some(error) = validate(proposer, stage)? {
            assert_eq!(error.code(), code.parse::<u32>()?, "{line}");
            assert_eq!(
                format!("{}: {error}", error.detail(ID, SIGNER)),
                reason,
                "{line}"
            );
            assert_eq!(effects, "-");
        } else {
            assert_eq!(code, "0", "{line}");
            assert_eq!(bank_calls(rate, route)?, effects, "{line}");
        }
    }
    Ok(())
}

#[test]
fn only_modern_applications_register_cancellation() {
    for &sdk in SdkVersion::SUPPORTED {
        assert_eq!(
            sdk.has_proposal_cancellation(),
            sdk != SdkVersion::Celestia(CelestiaSdk::V0_46)
        );
    }
}
