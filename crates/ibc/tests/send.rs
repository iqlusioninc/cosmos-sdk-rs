//! Outgoing token handling with the v8 wire path and the v10 stored trace.

use cosmos_sdk_ibc::transfer::{SendAction, Trace, full_denom_path};

#[test]
fn outgoing_direction_matches_the_go_transfer_libraries() {
    for (v8, cases) in [
        (true, include_str!("send-v8.tsv")),
        (false, include_str!("send-v10.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 12);
        for line in cases.lines() {
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 5);
            let (channel, path, base) = (fields[0], fields[1], fields[2]);
            let full = full_denom_path(path, base);
            assert_eq!(full, fields[3]);
            let action = if v8 {
                SendAction::from_v8_path("transfer", channel, &full)
            } else {
                let first = Trace { path, base }.hops().next();
                SendAction::from_v10_hop("transfer", channel, first)
            };
            match action {
                SendAction::Burn => assert_eq!("-", fields[4], "{line}"),
                SendAction::Escrow(address) => {
                    assert_eq!(hex::encode(address), fields[4], "{line}");
                }
            }
        }
    }
}
