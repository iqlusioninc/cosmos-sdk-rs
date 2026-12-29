//! Staking keeper results after pending withdrawals and destination shares
//! both contribute to a redelegation slash.
use cosmos_sdk_coins::staking::{
    BONDED_POOL, BondStatus, ExchangeRate, NOT_BONDED_POOL, RedelegationDebit, RedelegationEntry,
    RedelegationSlash, UnbondingEntry,
};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn debit_pending(
    debit: &mut RedelegationDebit<'_>,
    balances: &mut [Int; 3],
    held: bool,
    writes: &mut Vec<String>,
) -> Result<()> {
    for (index, (height, time, initial)) in
        [(6, 6, 6), (7, 5, 2), (8, 7, 3)].into_iter().enumerate()
    {
        let entry = UnbondingEntry {
            creation_height: height,
            completion_ns: time,
            initial_balance: &Int::from_u64(initial),
            balance: &balances[index],
        };
        if let Some(balance) = debit.apply(entry, held && index == 1)? {
            balances[index] = balance;
            writes.push(
                balances
                    .iter()
                    .map(Int::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
    }
    Ok(())
}

fn compare(sdk: SdkVersion, row: &str) -> Result<()> {
    let fields = row.split('\t').collect::<Vec<_>>();
    let [
        status,
        held,
        height,
        delegated,
        factor,
        assessed,
        tokens,
        shares,
        trace,
        burned,
    ] = fields.as_slice()
    else {
        return Err(row.into());
    };
    let status = BondStatus::from_i32(status.parse()?);
    let held = held.parse::<bool>()?;
    let factor = LegacyDec::from_str_go(factor)?;
    let mut slash = RedelegationSlash::new(sdk, height.parse()?, 5, &factor);
    let mut pending = [3, 2, 1].map(Int::from_u64);
    let mut writes = Vec::new();
    let mut delegation = LegacyDec::from_str_go(delegated)?;
    let mut stake = Int::from_u64(23);
    let mut supply = LegacyDec::new(20);
    for (creation_height, completion_ns, initial, dst) in
        [(6, 5, 10, "4"), (7, 6, 13, "7.5"), (8, 7, 1, "0.5")]
    {
        let entry = RedelegationEntry {
            creation_height,
            completion_ns,
            on_hold: held && creation_height == 6,
            initial_balance: &Int::from_u64(initial),
            shares_dst: &LegacyDec::from_str_go(dst)?,
        };
        let Some(mut debit) = slash.assess(entry)? else {
            continue;
        };
        if debit.check_unbonding() {
            debit_pending(&mut debit, &mut pending, held, &mut writes)?;
        }
        let Some(requested) = debit.shares()? else {
            continue;
        };
        if delegation.is_zero() {
            continue;
        }
        let taken = requested.min(delegation.clone());
        let next = ExchangeRate {
            tokens: &stake,
            shares: &supply,
        }
        .remove_shares(&taken)?;
        stake = next.tokens;
        supply = next.shares;
        delegation = delegation.checked_sub(&taken)?;
        slash.record_unbond(status, &next.payout)?;
    }
    let totals = slash.finish();
    assert_eq!(totals.assessed.to_string(), *assessed, "{row}");
    assert_eq!(stake.to_string(), *tokens, "{row}");
    assert_eq!(supply.to_string(), *shares, "{row}");
    assert_eq!(format!("[{}]", writes.join(";")), *trace, "{row}");
    let burns = [
        (BONDED_POOL, totals.bonded),
        (NOT_BONDED_POOL, totals.not_bonded),
    ]
    .into_iter()
    .filter(|(_, amount)| amount.is_positive())
    .map(|(pool, amount)| format!("{pool}:{amount}"))
    .collect::<Vec<_>>();
    assert_eq!(format!("[{}]", burns.join(";")), *burned, "{row}");
    Ok(())
}

#[test]
fn redelegation_slashes_match_all_pinned_keepers() -> Result<()> {
    for &sdk in SdkVersion::SUPPORTED {
        let rows = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/redelegation-slash-legacy.tsv")
        } else {
            include_str!("fixtures/redelegation-slash.tsv")
        };
        assert_eq!(rows.lines().count(), 54);
        for row in rows.lines() {
            compare(sdk, row)?;
        }
    }
    Ok(())
}

#[test]
fn a_zero_assessment_still_checks_the_destination_in_modern_releases() -> Result<()> {
    let factor = LegacyDec::from_str_go("0.5")?;
    for &sdk in SdkVersion::SUPPORTED {
        let legacy = sdk == SdkVersion::Celestia(CelestiaSdk::V0_46);
        let mut slash = RedelegationSlash::new(sdk, 1, 0, &factor);
        let entry = RedelegationEntry {
            creation_height: 1,
            completion_ns: 1,
            on_hold: false,
            initial_balance: &Int::one(),
            shares_dst: &LegacyDec::new(2),
        };
        let debit = slash.assess(entry)?.ok_or("skipped eligible entry")?;
        assert_eq!(debit.check_unbonding(), !legacy);
        assert_eq!(debit.shares()?, legacy.then(LegacyDec::one));
    }
    Ok(())
}

#[test]
fn unknown_destination_cannot_charge_either_pool() {
    let factor = LegacyDec::one();
    let mut slash = RedelegationSlash::new(SdkVersion::OsmosisV0_50_14V30, 0, 1, &factor);
    assert!(matches!(
        slash.record_unbond(BondStatus::Unspecified, &Int::one()),
        Err(cosmos_sdk_coins::staking::BurnError::UnknownStatus)
    ));
    let totals = slash.finish();
    assert!(totals.bonded.is_zero());
    assert!(totals.not_bonded.is_zero());
}
