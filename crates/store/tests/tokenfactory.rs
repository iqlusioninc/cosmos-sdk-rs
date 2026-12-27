//! Byte-for-byte keys for the Osmosis token factory and its Hub port.

use cosmos_sdk_store::{bank, tokenfactory};

#[test]
fn keys_use_the_full_denomination() {
    let denom = "factory/creator/alloyed/allETH";
    assert_eq!(
        bank::denom_key(bank::DENOM_METADATA, denom.as_bytes()),
        b"\x01factory/creator/alloyed/allETH"
    );
    assert_eq!(
        tokenfactory::authority_key(denom),
        b"denoms|factory/creator/alloyed/allETH|authoritymetadata"
    );
    assert_eq!(
        tokenfactory::before_send_hook_key(denom),
        b"denoms|factory/creator/alloyed/allETH|beforesendhook"
    );
    assert_eq!(tokenfactory::creator_prefix("creator"), b"creator|creator|");
    assert_eq!(
        tokenfactory::creator_key("creator", denom),
        b"creator|creator|factory/creator/alloyed/allETH"
    );
}
