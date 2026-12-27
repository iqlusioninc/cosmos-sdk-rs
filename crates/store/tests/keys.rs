//! Golden keys and metered call order across SDK releases.

use cosmos_sdk_store::bank::Write;
use cosmos_sdk_store::{auth, bank, distribution, length_prefixed, staking};
use cosmos_sdk_version::{CelestiaSdk as C, SdkVersion};

const LEGACY: SdkVersion = SdkVersion::Celestia(C::V0_46);
const OWNER: &[u8] = &[2, 9, 8];
const DENOM: &[u8] = b"uatom";
const PRIMARY: &[u8] = b"\x02\x02\x09\x08uatom";
const INDEX: &[u8] = b"\x03uatom\0\x02\x09\x08";

#[test]
fn legacy_checks_the_index_only_after_setting_the_balance() {
    assert_eq!(
        bank::balance_writes(LEGACY, OWNER, DENOM, Some(vec![b'7'])),
        [
            Write::Set(PRIMARY.to_vec(), vec![b'7']),
            Write::InsertIfMissing(INDEX.to_vec(), vec![0])
        ]
    );
    assert_eq!(
        bank::balance_writes(LEGACY, OWNER, DENOM, None),
        [
            Write::Remove(PRIMARY.to_vec()),
            Write::Remove(INDEX.to_vec())
        ]
    );
}

#[test]
fn collections_refresh_the_empty_index_before_the_primary() {
    for sdk in [
        SdkVersion::Celestia(C::V0_50Celestia1_29),
        SdkVersion::Celestia(C::V0_52_12),
        SdkVersion::UpstreamV0_53_9,
        SdkVersion::OsmosisV0_50_14V30,
    ] {
        assert_eq!(
            bank::balance_writes(sdk, OWNER, DENOM, Some(vec![b'7'])),
            [
                Write::Set(INDEX.to_vec(), vec![]),
                Write::Set(PRIMARY.to_vec(), vec![b'7'])
            ]
        );
        assert_eq!(
            bank::balance_writes(sdk, OWNER, DENOM, None),
            [
                Write::Remove(INDEX.to_vec()),
                Write::Remove(PRIMARY.to_vec())
            ]
        );
    }
}

#[test]
fn terminal_and_nonterminal_bank_fields() -> Result<(), std::num::TryFromIntError> {
    assert_eq!(length_prefixed(&[9, 8])?, OWNER);
    let contract = length_prefixed(&[0; 32])?;
    assert_eq!(contract[0], 32);
    assert_eq!(length_prefixed(&[0; 255])?[0], 255);
    assert!(length_prefixed(&[0; 256]).is_err());
    assert_eq!(bank::balance_prefix(OWNER), [2, 2, 9, 8]);
    assert_eq!(bank::denom_key(bank::SUPPLY, DENOM), b"\x00uatom");
    assert_eq!(bank::balance_key(OWNER, DENOM), PRIMARY);
    assert_eq!(bank::reverse_key(OWNER, DENOM), INDEX);
    Ok(())
}

#[test]
fn delegation_order_and_period_endianness_are_key_specific() {
    let operator = &[1, 5];
    assert_eq!(staking::delegation(OWNER, operator), [0x31, 2, 9, 8, 1, 5]);
    assert_eq!(
        distribution::starting_info(operator, OWNER),
        [4, 1, 5, 2, 9, 8]
    );
    let period = 0x0102_0304_0506_0708;
    assert_eq!(
        distribution::historical(operator, period),
        [5, 1, 5, 8, 7, 6, 5, 4, 3, 2, 1]
    );
    assert_eq!(
        distribution::slash_event(operator, 9, period),
        [8, 1, 5, 0, 0, 0, 0, 0, 0, 0, 9, 1, 2, 3, 4, 5, 6, 7, 8]
    );
}

#[test]
fn account_addresses_are_terminal_and_the_index_survives_sequence_updates() {
    let address = [7; 20];
    let primary = auth::account_key(&address);
    assert_eq!(primary, [&[1][..], &address].concat());
    assert_eq!(auth::account_key(&[5; 32]).len(), 33);
    assert_eq!(
        auth::number_key(0x0102_0304_0506_0708),
        b"accountNumber\x01\x02\x03\x04\x05\x06\x07\x08"
    );
    assert_eq!(
        auth::next_number_key(SdkVersion::Celestia(C::V0_46)),
        b"globalAccountNumber"
    );
    for sdk in [
        SdkVersion::OsmosisV0_50_14V30,
        SdkVersion::UpstreamV0_53_9,
        SdkVersion::Celestia(C::V0_52_12),
    ] {
        assert_eq!(auth::next_number_key(sdk), &[2]);
    }
}

#[test]
fn historical_keys_keep_their_migration_boundary() {
    let legacy = SdkVersion::Celestia(C::V0_46);
    let modern = SdkVersion::OsmosisV0_50_14V30;
    assert_eq!(
        staking::historical_info(legacy.store_layout(), 256),
        b"\x50256"
    );
    assert_eq!(
        staking::historical_info(modern.store_layout(), 256),
        b"\x50\x00\x00\x00\x00\x00\x00\x01\x00"
    );
    assert_eq!(staking::VALIDATOR_UPDATES, &[0x61]);
}
