//! ICS-20 paths captured with the application module graphs.
use cosmos_sdk_ibc::IbcGo;
use cosmos_sdk_ibc::transfer::{
    full_denom_path, ibc_denom, receiver_chain_is_source, sender_chain_is_source,
};

#[test]
fn traces_match_go_for_each_release() -> Result<(), String> {
    for (release, cases) in [
        (IbcGo::V8, include_str!("traces-v8.tsv")),
        (IbcGo::V10, include_str!("traces-v10.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 49);
        for row in cases.lines() {
            let columns: Vec<_> = row.split('\t').collect();
            let [raw, base, full, local, receiver, sender] = columns.as_slice() else {
                return Err(format!("invalid fixture row {row}"));
            };
            let trace = release.parse_denom(raw);
            assert_eq!(trace.base, *base, "{release:?} {raw}");
            assert_eq!(full_denom_path(trace.path, trace.base), *full);
            assert_eq!(ibc_denom(trace.path, trace.base), *local);
            let joined: Vec<_> = trace
                .hops()
                .flat_map(|(port, channel)| [port, channel])
                .collect();
            assert_eq!(joined.join("/"), trace.path);
            assert_eq!(
                receiver_chain_is_source("transfer", "channel-0", raw),
                *receiver == "true"
            );
            assert_eq!(
                sender_chain_is_source("transfer", "channel-0", raw),
                *sender == "true"
            );
        }
    }
    Ok(())
}

#[test]
fn a_client_hop_changes_the_stored_trace_but_preserves_the_token_hash() {
    let raw = "transfer/channel-0/transfer/08-wasm-1369/0xabc";
    let a = IbcGo::V8.parse_denom(raw);
    let b = IbcGo::V10.parse_denom(raw);
    assert_eq!(a.path, "transfer/channel-0");
    assert_eq!(a.base, "transfer/08-wasm-1369/0xabc");
    assert_eq!(b.path, "transfer/channel-0/transfer/08-wasm-1369");
    assert_eq!(b.base, "0xabc");
    assert_eq!(ibc_denom(a.path, a.base), ibc_denom(b.path, b.base));
}

#[test]
fn long_paths_borrow_the_original_components() {
    let mut raw = "p/channel-1/".repeat(10_000);
    raw.push_str("factory/owner/name");
    for release in [IbcGo::V8, IbcGo::V10] {
        let trace = release.parse_denom(&raw);
        assert_eq!(trace.path.as_ptr(), raw.as_ptr());
        assert_eq!(trace.base, "factory/owner/name");
        assert_eq!(trace.hops().count(), 10_000);
    }
}

#[test]
fn channel_suffixes_preserve_the_ibc_digit_limit() {
    use cosmos_sdk_ibc::transfer::is_valid_channel_id;
    for spelling in ["0", "00000000000000000001", "18446744073709551615"] {
        assert!(is_valid_channel_id(&format!("channel-{spelling}")));
    }
    for spelling in [
        "",
        "+1",
        "0xff",
        "1_0",
        "１",
        "000000000000000000001",
        "18446744073709551616",
    ] {
        assert!(!is_valid_channel_id(&format!("channel-{spelling}")));
    }
}
