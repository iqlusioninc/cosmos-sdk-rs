//! Refunds driven through `WriteAcknowledgementForForwardedPacket`, including
//! which account supplied the funds and the resulting total escrow.
use cosmos_sdk_ibc::{
    IbcVersion,
    forward::{Middleware, PacketForwardVersion, RefundAction},
};

#[test]
fn refund_path_and_bank_denom_match_the_go_keeper() -> Result<(), &'static str> {
    use IbcVersion::{
        CelestiaV8_7_2, CelestiaV8_7_3, CelestiaV8_8_0, UpstreamV8_7_0, UpstreamV8_8_0,
        UpstreamV10_7_0,
    };
    use PacketForwardVersion::{CelestiaV8_2_1, UpstreamV8_2_0, UpstreamV10_6_0};
    let v8 = include_str!("forward-refund-v8.tsv");
    let v10 = include_str!("forward-refund-v10.tsv");
    for (version, host, cases) in [
        (UpstreamV8_2_0, UpstreamV8_7_0, v8),
        (UpstreamV8_2_0, CelestiaV8_7_2, v8),
        (UpstreamV8_2_0, UpstreamV8_8_0, v8),
        (CelestiaV8_2_1, CelestiaV8_7_3, v8),
        (CelestiaV8_2_1, CelestiaV8_8_0, v8),
        (UpstreamV10_6_0, UpstreamV10_7_0, v10),
    ] {
        let keeper = Middleware::for_releases(version, host).ok_or("unknown release")?;
        assert_eq!(cases.lines().count(), 66);
        for line in cases.lines() {
            let cols = line.split('\t').collect::<Vec<_>>();
            let [out, inbound, full, local, effects] = cols.as_slice() else {
                return Err("unexpected keeper output");
            };
            let refund = keeper.refund(("transfer", out), ("transfer", inbound), full);
            assert_eq!(refund.trace.bank_denom(), *local, "{host:?} {line}");
            let steps = match refund.action {
                RefundAction::MoveEscrow => "move,ack",
                RefundAction::BurnEscrow => "deposit,burn,read,7,ack",
                RefundAction::MintToEscrow => "mint,withdraw,read,13,ack",
            };
            assert_eq!(steps, *effects, "{host:?} {line}");
        }
    }
    Ok(())
}
