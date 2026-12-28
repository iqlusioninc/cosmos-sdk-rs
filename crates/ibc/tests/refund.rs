//! Restore the sender's local denomination on timeout or error acknowledgement.
use cosmos_sdk_ibc::{
    IbcGo,
    transfer::{ReceiveAction, full_denom_path},
};

#[test]
fn refund_keeps_the_sent_trace_and_reverses_the_go_bank_movement() {
    for (version, cases) in [
        (IbcGo::V8, include_str!("refund-v8.tsv")),
        (IbcGo::V10, include_str!("refund-v10.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 100);
        for line in cases.lines() {
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 6);
            let refund = version.refund_denom(("transfer", fields[0]), fields[1]);
            assert_eq!(refund.base, fields[2], "{line}");
            assert_eq!(
                full_denom_path(&refund.path, &refund.base),
                fields[3],
                "{line}"
            );
            assert_eq!(refund.bank_denom(), fields[4], "{line}");
            assert_eq!(
                fields[5].parse::<bool>(),
                Ok(refund.action == ReceiveAction::Unescrow),
                "{line}"
            );
        }
    }
}

#[test]
fn refund_and_receipt_on_the_same_channel_have_different_effects() {
    let channel = ("transfer", "channel-8");
    let packet = "transfer/channel-8/transfer/channel-212/ucrbrus";
    for version in [IbcGo::V8, IbcGo::V10] {
        let returned = version.receive_denom(channel, ("transfer", "channel-122"), packet);
        let refund = version.refund_denom(channel, packet);
        assert_eq!(returned.action, ReceiveAction::Unescrow);
        assert_eq!(returned.path, "transfer/channel-212");
        assert_eq!(refund.action, ReceiveAction::Mint);
        assert_eq!(refund.path, "transfer/channel-8/transfer/channel-212");
        assert_ne!(returned.bank_denom(), refund.bank_denom());
    }
}
