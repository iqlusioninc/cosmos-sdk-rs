//! Inbound state checks recorded with both ibc-go channel keepers.
use cosmos_sdk_ibc::IbcGo;

#[test]
fn receive_and_acknowledgement_follow_the_host() -> Result<(), Box<dyn std::error::Error>> {
    for (host, rows) in [
        (IbcGo::V8, include_str!("inbound-v8.tsv")),
        (IbcGo::V10, include_str!("inbound-v10.tsv")),
    ] {
        assert_eq!(rows.lines().count(), 13);
        for row in rows.lines().skip(1) {
            let columns: Vec<_> = row.split('\t').collect();
            let [state, recv, ack] = columns.as_slice() else {
                return Err(row.into());
            };
            let allowed = host.allows_inbound_packet_channel_state(state.parse()?);
            assert_eq!(allowed, recv.parse::<bool>()?, "{host:?} receive {row}");
            assert_eq!(
                allowed,
                ack.parse::<bool>()?,
                "{host:?} acknowledgement {row}"
            );
        }
    }
    Ok(())
}
