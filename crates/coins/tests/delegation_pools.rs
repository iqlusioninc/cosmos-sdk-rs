//! Match the calls made by the SDK staking keeper at the bank boundary.
use cosmos_sdk_coins::staking::{
    BONDED_POOL, BondStatus, DelegationTransfer, NOT_BONDED_POOL, delegation_transfer,
};

#[test]
fn delegation_funding_matches_go() -> Result<(), Box<dyn std::error::Error>> {
    let rows = include_str!("fixtures/delegation-pools.tsv");
    assert_eq!(rows.lines().count(), 32);
    for row in rows.lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [from, to, account, expected] = fields.as_slice() else {
            return Err(format!("invalid staking pool row {row}").into());
        };
        let source = BondStatus::from_i32(from.parse()?);
        let destination = BondStatus::from_i32(to.parse()?);
        let actual = match delegation_transfer(source, destination, account.parse()?) {
            Ok(DelegationTransfer::FromAccount(pool)) => format!("account>{pool}"),
            Ok(DelegationTransfer::Bond) => format!("{NOT_BONDED_POOL}>{BONDED_POOL}"),
            Ok(DelegationTransfer::Unbond) => format!("{BONDED_POOL}>{NOT_BONDED_POOL}"),
            Ok(DelegationTransfer::Stay) => "stay".to_owned(),
            Err(error) => format!("error:{}", error.message()),
        };
        assert_eq!(actual, *expected, "{row}");
    }
    Ok(())
}

#[test]
fn enum_numbers_and_names_match_staking_protobuf() {
    for (value, name) in [
        (0, "BOND_STATUS_UNSPECIFIED"),
        (1, "BOND_STATUS_UNBONDED"),
        (2, "BOND_STATUS_UNBONDING"),
        (3, "BOND_STATUS_BONDED"),
    ] {
        let status = BondStatus::from_i32(value);
        assert_eq!(status as i32, value);
        assert_eq!(status.as_str(), name);
    }
    assert_eq!(BondStatus::from_i32(-1), BondStatus::Unspecified);
    assert_eq!(BondStatus::from_i32(4), BondStatus::Unspecified);
}
