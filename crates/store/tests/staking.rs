//! Validator rank and delegation index wire keys.

use cosmos_sdk_store::{length_prefixed, staking};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn only_modern_delegations_have_an_empty_reverse_entry() -> Result<(), std::num::TryFromIntError> {
    let owner = length_prefixed(&[0xaa, 0xbb])?;
    let val = length_prefixed(&[0xcc, 0xdd, 0xee])?;
    let legacy = SdkVersion::Celestia(CelestiaSdk::V0_46);
    let old = staking::delegation_keys(legacy.store_layout(), &owner, &val);
    assert_eq!(old.primary, [0x31, 2, 0xaa, 0xbb, 3, 0xcc, 0xdd, 0xee]);
    assert_eq!(old.by_validator, None);
    for version in [
        SdkVersion::UpstreamV0_53_9,
        SdkVersion::OsmosisV0_50_14V30,
        SdkVersion::Celestia(CelestiaSdk::V0_52_12),
    ] {
        let keys = staking::delegation_keys(version.store_layout(), &owner, &val);
        assert_eq!(keys.primary, old.primary);
        assert_eq!(
            keys.by_validator,
            Some(vec![0x71, 3, 0xcc, 0xdd, 0xee, 0xaa, 0xbb])
        );
    }
    Ok(())
}

#[test]
fn power_index_orders_by_descending_power_then_ascending_address()
-> Result<(), std::num::TryFromIntError> {
    let first = length_prefixed(&[0x0a, 0xff, 0x80])?;
    let next = length_prefixed(&[0x0b, 0x00, 0x02])?;
    let highest = staking::power_index(5000, &first);
    assert_eq!(
        highest,
        [0x23, 0, 0, 0, 0, 0, 0, 0x13, 0x88, 3, 0xf5, 0x00, 0x7f]
    );
    assert_eq!(staking::operator_from_power_index(&highest), first[1..]);
    assert!(highest > staking::power_index(5000, &next));
    assert!(staking::power_index(5000, &next) > staking::power_index(4999, &first));
    assert_eq!(
        staking::last_validator_power(&first),
        [0x11, 3, 0x0a, 0xff, 0x80]
    );
    assert_eq!(staking::LAST_TOTAL_POWER, &[0x12]);
    Ok(())
}

#[test]
fn maximum_length_and_power_use_the_original_wire_bits() -> Result<(), std::num::TryFromIntError> {
    let operator = length_prefixed(&[0x31; 255])?;
    let key = staking::power_index(-1, &operator);
    assert_eq!(&key[1..9], &[255; 8]);
    assert_eq!(key[9], 255);
    assert_eq!(staking::operator_from_power_index(&key), [0x31; 255]);
    assert_eq!(
        staking::operator_from_power_index(&key[..9]),
        Vec::<u8>::new()
    );
    Ok(())
}
