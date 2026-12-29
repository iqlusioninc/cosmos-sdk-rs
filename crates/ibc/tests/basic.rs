//! Classic packet validation, including the v10 size check and SDK error order.

use cosmos_sdk_ibc::{
    Height, IbcGo,
    packet::{BasicPacket, PacketError},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn basic_validation_matches_pinned_go_releases() -> Result<()> {
    for (host, vectors) in [
        (IbcGo::V8, include_str!("basic-v8.tsv")),
        (IbcGo::V10, include_str!("basic-v10.tsv")),
    ] {
        assert_eq!(vectors.lines().count(), 20);
        for row in vectors.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [src, dst, sc, dc, seq, revision, height, ts, len, want] = fields.as_slice() else {
                return Err("malformed packet vector".into());
            };
            let bytes = |s: &str| hex::decode(s).map_err(|e| e.to_string());
            let packet = BasicPacket {
                source_port: &bytes(src)?,
                destination_port: &bytes(dst)?,
                source_channel: &bytes(sc)?,
                destination_channel: &bytes(dc)?,
                sequence: seq.parse()?,
                timeout_height: Height::new(revision.parse()?, height.parse()?),
                timeout_timestamp: ts.parse()?,
                data_len: len.parse()?,
            };
            let actual = match host.validate_packet(packet) {
                Ok(()) => "ok".to_owned(),
                Err(PacketError::Identifier { field, id, reason }) => format!(
                    "host/2:{field}: {}: invalid identifier",
                    reason.log(std::str::from_utf8(id)?)
                ),
                Err(PacketError::Invalid(reason)) => format!("channel/13:{reason}: invalid packet"),
            };
            assert_eq!(actual, *want, "{host:?} {row}");
        }
    }
    Ok(())
}

#[test]
fn invalid_identifier_retains_the_exact_input_bytes() {
    let packet = BasicPacket {
        source_port: b"ab\xff",
        destination_port: b"",
        source_channel: b"",
        destination_channel: b"",
        sequence: 0,
        timeout_height: Height::default(),
        timeout_timestamp: 0,
        data_len: 0,
    };
    for host in [IbcGo::V8, IbcGo::V10] {
        assert!(matches!(
            host.validate_packet(packet),
            Err(PacketError::Identifier {
                field: "invalid source port ID",
                id: b"ab\xff",
                ..
            })
        ));
    }
}
