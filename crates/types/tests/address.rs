//! Reference bytes from types/address in github.com/cosmos/cosmos-sdk v0.53.9.
//! The Celestia and Osmosis SDKs use the same module and derivation rules.

use cosmos_sdk_types::address::{hash, module, module_with_key};

#[test]
fn unkeyed_and_keyed_accounts_use_distinct_wire_formats() {
    assert_eq!(
        hex::encode(module("gov")),
        "7b5fe22b5446f7c62ea27b8bd71cef94e03f3df2"
    );
    assert_eq!(
        hex::encode(module_with_key("wasm", &[])),
        "fb577e36b73c5e9ddc9dca2242169c8e330142b41b00597369b1893a6833b1f7"
    );
    let classic = [7_u64.to_be_bytes(), 1_u64.to_be_bytes()].concat();
    assert_eq!(
        hex::encode(module_with_key("wasm", &classic)),
        "17f7db13dea45aa4cf24bb78e13c738f0b381c70cc57c6dc5938f0a452ae2920"
    );
    assert_eq!(
        hex::encode(module_with_key("forwarding", &[1])),
        "9fdfc00556e1dfd2f96278b7c008dc7ef2aa3a1058a2b9b13fc5b68fc78005cb"
    );
}

#[test]
fn each_additional_ica_key_derives_from_the_previous_account() {
    let parent = module_with_key("interchainaccounts", b"icahost-accounts");
    let derived = hash(
        &parent,
        &[b"connection-7", b"icacontroller-owner", &[0, 255]],
    );
    assert_eq!(
        hex::encode(derived),
        "f8a528d086986fc6f235ead310fef106d1508f0a5cdabf9be880d26159421ff9"
    );
}

#[test]
fn osmosis_intermediary_hashes_the_original_channel_and_sender() {
    let sender = b"noble1duux6n4zwhuk6wcg6n3vjva2tcyv95mwwkkemn";
    let intermediary = hash(
        b"ibc-wasm-hook-intermediary",
        &[b"channel-750", b"/", sender],
    );
    assert_eq!(
        hex::encode(intermediary),
        "d01689751159f7711110563672aac6ee2d1a6a3618c2157f2a969f41c2efd074"
    );
}
