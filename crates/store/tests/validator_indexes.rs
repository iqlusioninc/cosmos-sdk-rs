//! Reverse the secondary indexes used by validator-oriented staking scans.

use cosmos_sdk_store::staking::ValidatorIndex::{
    RedelegationDestination, RedelegationSource, Unbonding,
};

#[test]
fn validator_scans_recover_go_primary_keys() -> Result<(), Box<dyn std::error::Error>> {
    let cases = include_str!("fixtures/validator-indexes.tsv");
    assert_eq!(cases.lines().count(), 18);
    for line in cases.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let &[kind, prefix, index, primary] = fields.as_slice() else {
            return Err("malformed validator index case".into());
        };
        let lookup = match kind {
            "unbonding" => Unbonding,
            "outgoing" => RedelegationSource,
            "incoming" => RedelegationDestination,
            _ => return Err("unknown validator index".into()),
        };
        let prefix = hex::decode(prefix)?;
        let index = hex::decode(index)?;
        let primary = hex::decode(primary)?;
        assert_eq!(lookup.prefix(&prefix[1..]), prefix);
        assert!(index.starts_with(&prefix));
        assert_eq!(lookup.primary(&index), Some(primary));
    }
    Ok(())
}

#[test]
fn final_length_is_reconstructed_from_the_remaining_address() {
    assert_eq!(
        Unbonding.primary(&[0x33, 1, 9, 7, 1, 2]),
        Some(vec![0x32, 2, 1, 2, 1, 9])
    );
    assert_eq!(
        RedelegationSource.primary(&[0x35, 1, 9, 1, 2, 0, 3]),
        Some(vec![0x34, 1, 2, 1, 9, 1, 3])
    );
    assert_eq!(
        RedelegationDestination.primary(&[0x36, 1, 9, 1, 2, 4, 3]),
        Some(vec![0x34, 1, 2, 1, 3, 1, 9])
    );
}

#[test]
fn truncated_or_unrelated_entries_do_not_produce_keys() {
    for (lookup, bytes) in [
        (Unbonding, &[0x33, 1, 2, 1, 3][..]),
        (RedelegationSource, &[0x35, 1, 2, 1, 3, 1, 4]),
        (RedelegationDestination, &[0x36, 1, 2, 1, 3, 1, 4]),
    ] {
        for end in 0..bytes.len() {
            assert_eq!(lookup.primary(&bytes[..end]), None);
        }
        let mut other = bytes.to_vec();
        other[0] = 0x31;
        assert_eq!(lookup.primary(&other), None);
        let mut long = bytes.to_vec();
        long.extend([1; 255]);
        assert_eq!(lookup.primary(&long), None);
    }
    assert_eq!(Unbonding.primary(&[0x33, 255, 1]), None);
    assert_eq!(RedelegationSource.primary(&[0x35, 1, 2, 255, 3]), None);
}
