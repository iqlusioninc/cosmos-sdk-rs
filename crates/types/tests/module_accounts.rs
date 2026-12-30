//! Compare the complete module map, including retained addresses, with
//! each application's public bank policy in conformance/address/modules.

use cosmos_sdk_types::address::{ModuleAccounts, module};
use std::collections::BTreeSet;
use std::fmt::Write as _;

fn compare(accounts: ModuleAccounts, expected: &str) -> std::fmt::Result {
    let registered = accounts.registered_addresses();
    assert_eq!(registered.len(), accounts.permissions.len());
    let blocked = accounts.blocked_addresses();
    compare_sets(&registered, &blocked, expected)
}

fn compare_sets(
    registered: &BTreeSet<[u8; 20]>,
    blocked: &BTreeSet<[u8; 20]>,
    expected: &str,
) -> std::fmt::Result {
    let mut rows = String::new();
    for address in registered.union(blocked) {
        writeln!(
            rows,
            "{}\t{}\t{}",
            hex::encode(address),
            registered.contains(address),
            blocked.contains(address)
        )?;
    }
    assert_eq!(rows, expected);
    Ok(())
}

#[test]
fn celestia_bank_recipients_match_the_go_app() -> std::fmt::Result {
    // Permission bits do not affect receipt. Only the registered names matter.
    let accounts = ModuleAccounts {
        permissions: &[
            ("fee_collector", &[]),
            ("distribution", &[]),
            ("gov", &[]),
            ("mint", &[]),
            ("bonded_tokens_pool", &[]),
            ("not_bonded_tokens_pool", &[]),
            ("transfer", &[]),
            ("interchainaccounts", &[]),
            ("hyperlane", &[]),
            ("warp", &[]),
            ("forwarding", &[]),
            ("fibre", &[]),
        ],
        receivers: &["gov"],
        also_blocked: &[],
    };
    compare(accounts, include_str!("fixtures/modules-celestia.tsv"))?;
    let old = accounts.registered_addresses_for(|name| {
        !matches!(name, "hyperlane" | "warp" | "forwarding" | "fibre")
    });
    compare_sets(&old, &old, include_str!("fixtures/modules-v1.tsv"))?;
    let active = |name: &str| !matches!(name, "forwarding" | "fibre");
    let registered = accounts.registered_addresses_for(active);
    let blocked = accounts
        .blocked_encoded_addresses_for("celestia", active)
        .map_err(|_| std::fmt::Error)?;
    compare_sets(
        &registered,
        &blocked,
        include_str!("fixtures/modules-v4-v6.tsv"),
    )
}

#[test]
fn osmosis_bank_recipients_match_the_go_app() -> std::fmt::Result {
    // Permission bits do not affect receipt. Only the registered names matter.
    let accounts = ModuleAccounts {
        permissions: &[
            ("fee_collector", &[]),
            ("distribution", &[]),
            ("ibchooks", &[]),
            ("interchainaccounts", &[]),
            ("interchainquery", &[]),
            ("mint", &[]),
            ("developer_vesting_unvested", &[]),
            ("bonded_tokens_pool", &[]),
            ("not_bonded_tokens_pool", &[]),
            ("gov", &[]),
            ("transfer", &[]),
            ("gamm", &[]),
            ("incentives", &[]),
            ("protorev", &[]),
            ("lockup", &[]),
            ("poolincentives", &[]),
            ("superfluid", &[]),
            ("txfees", &[]),
            ("non_native_fee_collector", &[]),
            ("non_native_fee_collector_stakers", &[]),
            ("non_native_fee_collector_community_pool", &[]),
            ("non_native_fee_collector_burn", &[]),
            ("taker_fee_collector", &[]),
            ("taker_fee_staking_rewards_buffer", &[]),
            ("wasm", &[]),
            ("tokenfactory", &[]),
            ("valsetpref", &[]),
            ("poolmanager", &[]),
            ("cosmwasmpool", &[]),
            ("auction", &[]),
            ("smartaccount", &[]),
        ],
        receivers: &["protorev"],
        also_blocked: &[],
    };
    compare(accounts, include_str!("fixtures/modules-osmosis.tsv"))
}

#[test]
fn gaia_bank_recipients_match_the_go_app() -> std::fmt::Result {
    // Permission bits do not affect receipt. Only the registered names matter.
    let accounts = ModuleAccounts {
        permissions: &[
            ("fee_collector", &[]),
            ("distribution", &[]),
            ("interchainaccounts", &[]),
            ("mint", &[]),
            ("bonded_tokens_pool", &[]),
            ("not_bonded_tokens_pool", &[]),
            ("gov", &[]),
            ("transfer", &[]),
            ("wasm", &[]),
            ("feemarket", &[]),
            ("feemarket-fee-collector", &[]),
            ("tokenfactory", &[]),
        ],
        receivers: &["gov"],
        also_blocked: &["consumer_rewards_pool"],
    };
    compare(accounts, include_str!("fixtures/modules-gaia.tsv"))
}

#[test]
fn activation_is_separate_from_retained_addresses() {
    let accounts = ModuleAccounts {
        permissions: &[("gov", &["burner"]), ("mint", &["minter"]), ("fibre", &[])],
        receivers: &["gov"],
        also_blocked: &["retired"],
    };
    let initial = accounts.blocked_addresses_for(|name| name != "fibre");
    let current = accounts.blocked_addresses();
    assert_eq!(
        accounts.registered_addresses_for(|name| name != "fibre"),
        BTreeSet::from([module("gov"), module("mint")])
    );
    assert!(accounts.registered_addresses().contains(&module("gov")));
    assert!(!accounts.registered_addresses().contains(&module("retired")));
    assert_eq!(initial, BTreeSet::from([module("mint"), module("retired")]));
    assert_eq!(
        current,
        BTreeSet::from([module("mint"), module("retired"), module("fibre")])
    );
    assert!(!current.contains([0u8; 32].as_slice()));
}

#[test]
fn encoded_addresses_apply_the_prefix_before_removing_the_plain_receiver()
-> Result<(), cosmos_sdk_types::address::bech32::EncodeError> {
    use cosmos_sdk_types::address::bech32::convert_and_encode;
    let accounts = ModuleAccounts {
        permissions: &[("gov", &[]), ("mint", &[]), ("fibre", &[])],
        receivers: &["gov"],
        also_blocked: &["retired"],
    };
    for prefix in ["celestia", "test"] {
        let blocked = accounts.blocked_encoded_addresses_for(prefix, |name| name != "fibre")?;
        assert_eq!(
            blocked,
            BTreeSet::from([
                module(&convert_and_encode(prefix, &module("gov"))?),
                module(&convert_and_encode(prefix, &module("mint"))?),
                module("retired"),
            ])
        );
        assert!(!blocked.contains(&module("gov")));
    }
    assert!(
        accounts
            .blocked_encoded_addresses_for("", |_| true)
            .is_err()
    );
    Ok(())
}
