//! Persistent key grammar, memory store keys and SDK owner lookup.

use cosmos_sdk_capability::{
    KEY_INDEX, KEY_PREFIX_INDEX_CAPABILITY, Owner, fwd_capability_key, index_from_key,
    index_to_key, owners_index, owners_key, rev_capability_key,
};

#[test]
fn exact_owner_keys_sort_by_number() {
    assert_eq!(KEY_INDEX, b"index");
    assert_eq!(KEY_PREFIX_INDEX_CAPABILITY, b"capability_index");
    assert_eq!(owners_key(257), b"capability_index\0\0\0\0\0\0\x01\x01");
    assert!(owners_key(255) < owners_key(256));
    for index in [0, 1, 1024, 111_190, u64::MAX] {
        let mut key = owners_key(index);
        assert_eq!(owners_index(&key), Some(index));
        key.push(0);
        assert_eq!(owners_index(&key), None);
    }
    assert_eq!(owners_index(b"capability_index"), None);
    assert_eq!(owners_index(b"capability_index1234567"), None);
    assert_eq!(owners_index(b"bad12345678"), None);
}

#[test]
fn sdk_index_values_keep_their_legacy_width_rules() {
    assert_eq!(index_from_key(&[]), Some(0));
    assert_eq!(index_from_key(&[1; 7]), None);
    assert_eq!(index_from_key(&index_to_key(91)), Some(91));
    assert_eq!(index_from_key(&[0xff; 9]), Some(u64::MAX));
    assert_eq!(
        rev_capability_key("ibc", "ports/transfer"),
        b"ibc/rev/ports/transfer"
    );
    assert_eq!(fwd_capability_key("ibc", 15), b"ibc/fwd/000000000000000f");
}

#[test]
fn membership_uses_the_joined_order_and_exact_fields() {
    fn owner<'a>(module: &'a str, name: &'a str) -> Owner<'a> {
        Owner { module, name }
    }
    let entries = [
        owner("a-", "channel"),
        owner("a", "b/c"),
        owner("transfer", "channel"),
    ];
    // The '-' in "a-" sorts before the '/' in "a/b/c".
    assert_eq!(owner("a", "b/c").position(&entries, |o| *o), (1, true));
    assert_eq!(owner("a/b", "c").position(&entries, |o| *o), (1, false));
    assert_eq!(
        owner("ibc", "channel").position(&entries, |o| *o),
        (2, false)
    );
    assert_eq!(
        owner("transfer", "channel").position(&entries, |o| *o),
        (2, true)
    );
    assert_eq!(owner("z", "port").position(&entries, |o| *o), (3, false));
}
