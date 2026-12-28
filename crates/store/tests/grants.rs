//! SDK authorization and fee grant key compatibility.
#![expect(
    clippy::similar_names,
    reason = "granter and grantee are the SDK roles in both modules"
)]

use cosmos_sdk_store::{
    grants::{self, Expiry},
    length_prefixed,
};

#[test]
fn grant_and_fee_indexes_use_opposite_address_order() {
    let granter = &[2, 0, 1];
    let grantee = &[1, 2];
    let grant = grants::authorization(granter, grantee, b"/m");
    assert_eq!(grant, [1, 2, 0, 1, 1, 2, b'/', b'm']);
    let allowance = grants::allowance(granter, grantee);
    assert_eq!(allowance, [0, 1, 2, 2, 0, 1]);

    let time = b"2026-12-27T14:02:38.871806841";
    let item = grants::authorization_expiry(time, granter, grantee);
    assert_eq!(item, [b"\x02".as_slice(), time, &[2, 0, 1, 1, 2]].concat());
    let fee = Expiry::Feegrant.key(time, &allowance[1..]);
    assert_eq!(fee, [b"\x01".as_slice(), time, &[1, 2, 2, 0, 1]].concat());
    for (queue, entry) in [(Expiry::Authz, item), (Expiry::Feegrant, fee)] {
        assert!(entry > queue.scan_end(time));
        assert!(entry < queue.scan_end(b"2026-12-27T14:02:38.871806842"));
    }
}

#[test]
fn empty_authz_granter_does_not_add_a_length_byte() {
    let key = grants::authorization(&[], &[1, 0x99], b"/\xff");
    assert_eq!(key, b"\x01\x01\x99/\xff");
}

#[test]
fn matches_osmosis_poolmanager_grant() -> Result<(), core::num::TryFromIntError> {
    // The application state before the MsgExec at 79,255,183.
    let granter = length_prefixed(
        b"\x57\x52\x6f\x57\x79\x23\xe8\xd0\xff\xf6\x34\x3a\x0c\x9a\xe4\xcf\xe5\x05\xcf\x8c",
    )?;
    let grantee = length_prefixed(
        b"\x10\x84\x21\x08\x42\x5b\xbc\x4d\x1d\xd1\x52\x96\x82\x50\x7e\x1c\x88\x38\xe5\xcc",
    )?;
    let msg = b"/osmosis.poolmanager.v1beta1.MsgSwapExactAmountIn";
    let key = grants::authorization(&granter, &grantee, msg);
    assert_eq!(key, b"\x01\x14\x57\x52\x6f\x57\x79\x23\xe8\xd0\xff\xf6\x34\x3a\x0c\x9a\xe4\xcf\xe5\x05\xcf\x8c\x14\x10\x84\x21\x08\x42\x5b\xbc\x4d\x1d\xd1\x52\x96\x82\x50\x7e\x1c\x88\x38\xe5\xcc/osmosis.poolmanager.v1beta1.MsgSwapExactAmountIn");
    Ok(())
}

#[test]
fn removing_an_expired_or_spent_type_preserves_the_sdk_queue_order() -> Result<(), &'static str> {
    let mut entries = vec!["a", "b", "c", "d"];
    let mut used = 0;
    assert!(grants::remove_from_queue(&mut entries, "b", |gas| {
        used += gas;
        Ok(())
    })?);
    assert_eq!(used, 40);
    assert_eq!(entries, ["a", "d", "c"]);
    let mut used = 0;
    assert!(!grants::remove_from_queue(
        &mut entries,
        "missing",
        |gas| {
            used += gas;
            Ok(())
        }
    )?);
    assert_eq!(used, 60);
    let rejected = grants::remove_from_queue(&mut entries, "a", |_| Err("out of gas"));
    assert_eq!(rejected, Err("out of gas"));
    assert_eq!(entries, ["a", "d", "c"]);
    let mut last = vec!["only"];
    assert!(grants::remove_from_queue(&mut last, "only", |_| Ok(()))?);
    assert_eq!(last, Vec::<&str>::new());
    Ok(())
}
