//! Compare the same classic IBC values against all three Go module graphs.

use cosmos_sdk_ibc::{Height, host, packet, tendermint, transfer};

const CLIENT: &str = "07-tendermint-12";
const PORT: &str = "transfer";
const CHANNEL: &str = "channel-141";

#[test]
fn classic_ibc_values_match_all_three_go_applications() -> Result<(), std::fmt::Error> {
    use std::fmt::Write as _;
    let mut encoded = String::new();
    let cases = [
        (0, 0, 0, 0, "", "uosmo"),
        (0, 1, 1, 1, "transfer/channel-0", "uatom"),
        (
            4,
            10,
            1_798_466_495_198_840_600,
            4_667_860,
            "transfer/channel-7/transfer/channel-9",
            "factory/a/token",
        ),
        (9, 0, 0, 10, "", "factory/a/b"),
        (
            1,
            u64::MAX,
            u64::MAX,
            12_345,
            "transfer/channel-10",
            "ibc/AB",
        ),
        (
            u64::MAX,
            u64::MAX,
            u64::MAX,
            u64::MAX,
            "transfer/channel-42",
            "gamm/pool/8",
        ),
    ];
    for (i, (revision, block, time, sequence, path, base)) in (0u8..).zip(cases) {
        let h = Height::new(revision, block);
        let data = &[0, i, 0xff];
        let denom = transfer::ibc_denom(path, base);
        let mut put =
            |key: &str, bytes: &[u8]| writeln!(&mut encoded, "{i}\t{key}\t{}", hex::encode(bytes));
        put("packet", &packet::commit_packet(time, h, data))?;
        put("ack", &packet::commit_acknowledgement(data))?;
        put("client", &host::full_client_state_key(CLIENT))?;
        put("consensus", &host::full_consensus_state_key(CLIENT, h))?;
        put("connection", &host::connection_key("connection-7"))?;
        put("connections", &host::client_connections_key(CLIENT))?;
        put("channel", &host::channel_key(PORT, CHANNEL))?;
        put("nextSend", &host::next_sequence_send_key(PORT, CHANNEL))?;
        put("nextRecv", &host::next_sequence_recv_key(PORT, CHANNEL))?;
        put("nextAck", &host::next_sequence_ack_key(PORT, CHANNEL))?;
        put(
            "commitment",
            &host::packet_commitment_key(PORT, CHANNEL, sequence),
        )?;
        put(
            "ackKey",
            &host::packet_acknowledgement_key(PORT, CHANNEL, sequence),
        )?;
        put(
            "receipt",
            &host::packet_receipt_key(PORT, CHANNEL, sequence),
        )?;
        put("processedTime", &tendermint::processed_time_key(h))?;
        put("processedHeight", &tendermint::processed_height_key(h))?;
        put("index", &tendermint::iteration_key(h))?;
        put("denom", denom.as_bytes())?;
        put("denomHash", &transfer::denom_trace_hash(path, base))?;
        put("escrow", &transfer::escrow_address(PORT, CHANNEL))?;
        put("total", &transfer::total_escrow_for_denom_key(&denom))?;
    }
    let expected = include_str!("vectors.tsv");
    assert_eq!(encoded.lines().count(), 120);
    assert_eq!(expected.lines().count(), encoded.lines().count());
    for (actual, reference) in encoded.lines().zip(expected.lines()) {
        assert_eq!(actual, reference);
    }
    Ok(())
}

#[test]
fn revisions_and_zero_timeout_match_classic_packets() {
    let height = Height::new(4, 10);
    let previous = Height::new(3, u64::MAX);
    assert!(previous < height);
    assert!(!packet::timeout_elapsed(height, 50, previous, 49));
    assert!(packet::timeout_elapsed(height, 50, previous, 50));
    assert!(packet::timeout_elapsed(height, 0, height, 0));
    assert!(!packet::timeout_elapsed(
        Height::default(),
        0,
        height,
        u64::MAX
    ));
    assert!(packet::timeout_elapsed(Height::new(4, 0), 0, height, 0));
    assert_eq!(
        tendermint::client_key(CLIENT, &tendermint::consensus_state_key(height)),
        host::full_consensus_state_key(CLIENT, height)
    );
}
