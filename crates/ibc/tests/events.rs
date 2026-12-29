//! Ordered events emitted by the actual classic channel keepers.

use cosmos_sdk_ibc::{
    Height, IbcGo,
    events::{MODULE, Operation, Packet},
};
use std::fmt::Write as _;

#[test]
fn packet_events_match_both_keepers_byte_for_byte() -> Result<(), std::fmt::Error> {
    for (host, rows) in [
        (IbcGo::V8, include_str!("packet-events-v8.tsv")),
        (IbcGo::V10, include_str!("packet-events-v10.tsv")),
    ] {
        let mut actual = String::new();
        for n in 0..2 {
            let plain = n == 0;
            let data: &[u8] = if plain { b"data" } else { &[0xff, 0, 10] };
            let ack: &[u8] = if plain { b"ack" } else { &[0, 0xfd] };
            let packet = Packet {
                sequence: if plain { 42 } else { u64::MAX },
                source_port: "transfer",
                source_channel: "channel-0",
                destination_port: "remote",
                destination_channel: "channel-19",
                data,
                timeout_height: if plain {
                    Height::new(4, 9)
                } else {
                    Height::default()
                },
                timeout_timestamp: if plain { 0 } else { u64::MAX },
                ordering: if plain {
                    "ORDER_UNORDERED"
                } else {
                    "ORDER_ORDERED"
                },
                connection: "connection-7",
            };
            for (index, op) in [
                Operation::Send,
                Operation::Receive,
                Operation::WriteAcknowledgement(ack),
                Operation::Acknowledge,
                Operation::Timeout,
            ]
            .into_iter()
            .enumerate()
            {
                let i = index * 2;
                write!(actual, "{n}\t{i}\t{}", op.name())?;
                for (name, value) in host.packet_attributes(op, &packet) {
                    write!(actual, "\t{name}={}", hex::encode(value.as_bytes()))?;
                }
                writeln!(actual)?;
                writeln!(
                    actual,
                    "{n}\t{}\tmessage\tmodule={}",
                    i + 1,
                    hex::encode(MODULE)
                )?;
            }
        }
        assert_eq!(actual, rows, "{host:?}");
    }
    Ok(())
}
