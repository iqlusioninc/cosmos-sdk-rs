//! Inbound local names under the SDK's two IBC-Go lines.
use cosmos_sdk_ibc::IbcGo;
use cosmos_sdk_ibc::transfer::{ReceiveAction, full_denom_path};

#[test]
fn receipt_paths_and_actions_match_go() -> Result<(), String> {
    for (version, rows) in [
        (IbcGo::V8, include_str!("receive-v8.tsv")),
        (IbcGo::V10, include_str!("receive-v10.tsv")),
    ] {
        let mut total = 0;
        for row in rows.lines() {
            let fields = row.split('\t').collect::<Vec<_>>();
            let [src, dst, raw, base, local, coin, release] = fields[..] else {
                return Err(row.to_owned());
            };
            let action = match release {
                "true" => ReceiveAction::Unescrow,
                "false" => ReceiveAction::Mint,
                _ => return Err(row.to_owned()),
            };
            let received = version.receive_denom(("transfer", src), ("transfer", dst), raw);
            assert_eq!(received.action, action, "{version:?}: {row}");
            let trace = received.trace();
            assert_eq!(trace.base, base, "{version:?}: {row}");
            assert_eq!(
                full_denom_path(trace.path, trace.base),
                local,
                "{version:?}: {row}"
            );
            assert_eq!(received.bank_denom(), coin, "{version:?}: {row}");
            total += 1;
        }
        assert_eq!(total, 100);
    }
    Ok(())
}

#[test]
fn only_the_first_hop_is_released() {
    let channel = ("transfer", "channel-0");
    let nested = "transfer/channel-0/transfer/channel-0/factory/osmo1abc/coin";
    for version in [IbcGo::V8, IbcGo::V10] {
        let local = version.receive_denom(channel, channel, nested);
        assert_eq!(local.action, ReceiveAction::Unescrow);
        assert_eq!(local.trace().path, "transfer/channel-0");
        assert_eq!(local.trace().base, "factory/osmo1abc/coin");
        let other = version.receive_denom(("other", "channel-0"), channel, nested);
        assert_eq!(other.action, ReceiveAction::Mint);
        assert_eq!(other.trace().hops().count(), 3);
    }
}
