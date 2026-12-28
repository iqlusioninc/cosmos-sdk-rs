//! The transfer keeper resolves the spend limit before constructing a packet.
//! The v8 message server still emits the original amount in its transfer event.

use cosmos_sdk_ibc::{IbcGo, transfer::SendAmount};

#[test]
fn bank_packet_and_event_amounts_match_the_go_keepers() {
    for (ibc, cases) in [
        (IbcGo::V8, include_str!("amount-v8.tsv")),
        (IbcGo::V10, include_str!("amount-v10.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 6);
        for line in cases.lines() {
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 7);
            let (requested, total, spendable) = (fields[0], fields[1], fields[2]);
            let (outcome, bank, packet, event) = (fields[3], fields[4], fields[5], fields[6]);
            let source = ibc.send_amount(requested);
            let amount = match source {
                SendAmount::Specified => requested,
                SendAmount::TotalBalance => total,
                SendAmount::SpendableBalance if spendable == "0" => {
                    assert_eq!(outcome, "invalid", "{line}");
                    continue;
                }
                SendAmount::SpendableBalance => spendable,
            };
            let larger = (amount.len(), amount) > (spendable.len(), spendable);
            if larger {
                assert_eq!(outcome, "insufficient", "{line}");
                continue;
            }
            assert_eq!(outcome, "ok", "{line}");
            assert_eq!(amount, bank, "{line}");
            assert_eq!(amount, packet, "{line}");
            assert_eq!(source.event_amount(requested, amount), event, "{line}");
        }
    }
}

#[test]
fn other_sdk_amounts_are_literal() {
    for version in [IbcGo::V8, IbcGo::V10] {
        for literal in [
            "0",
            "1",
            "115792089237316195423570985008687907853269984665640564039457584007913129639934",
        ] {
            assert_eq!(version.send_amount(literal), SendAmount::Specified);
        }
    }
}
