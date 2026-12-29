//! Actual `AfterDelegationModified` writes on the ten supported Go keepers.
use cosmos_sdk_coins::{
    distribution::{Period, StartingInfo},
    staking::ExchangeRate,
};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::SdkVersion;

#[test]
fn delegator_starting_info_matches_the_go_hook() -> Result<(), Box<dyn std::error::Error>> {
    let mut count = 0;
    for row in include_str!("fixtures/delegation-starts.tsv").lines() {
        let fields: Vec<_> = row.split('\t').collect();
        assert_eq!(fields.len(), 6);
        let height = fields[0].parse::<i64>()?;
        let current = fields[1].parse::<u64>()?;
        let tokens = Int::from_u64(fields[2].parse()?);
        let total = LegacyDec::from_str_go(fields[3])?;
        let shares = LegacyDec::from_str_go(fields[4])?;
        let rate = ExchangeRate {
            tokens: &tokens,
            shares: &total,
        };
        for &sdk in SdkVersion::SUPPORTED {
            let previous = Period::new(sdk, current).previous();
            let start = StartingInfo::from_shares(previous, height.cast_unsigned(), rate, &shares)?;
            let mut encoded = String::new();
            for byte in start.encode() {
                use std::fmt::Write as _;
                write!(encoded, "{byte:02x}")?;
            }
            assert_eq!(encoded, fields[5], "{sdk:?} {row}");
            count += 1;
        }
    }
    assert_eq!(count, 10 * SdkVersion::SUPPORTED.len());
    Ok(())
}

#[test]
fn stake_conversion_preserves_the_exchange_rate_error() {
    let tokens = Int::from_u64(7);
    let zero = LegacyDec::zero();
    let rate = ExchangeRate {
        tokens: &tokens,
        shares: &zero,
    };
    let shares = LegacyDec::one();
    assert_eq!(
        StartingInfo::from_shares(1, 2, rate, &shares),
        Err(cosmos_sdk_math::MathError::DivideByZero)
    );
}
