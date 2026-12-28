//! ICS-20 bytes captured independently with all three Go module graphs.
use cosmos_sdk_ibc::{IbcGo, transfer::PacketData};

#[test]
fn packet_bytes_match_each_go_release_and_direct_json() -> Result<(), String> {
    for (version, cases) in [
        (IbcGo::V8, include_str!("packets-v8.tsv")),
        (IbcGo::V10, include_str!("packets-v10.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 44);
        for (i, row) in cases.lines().enumerate() {
            let fields = row
                .split('\t')
                .map(hex::decode)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            let [denom, amount, sender, receiver, memo, expected, raw] = fields.as_slice() else {
                return Err(format!("bad packet row {i}"));
            };
            let data = PacketData {
                denom,
                amount,
                sender,
                receiver,
                memo,
            };
            assert_eq!(
                version.packet_bytes(&data),
                *expected,
                "{version:?} row {i}"
            );
            assert_eq!(data.marshal_json(), *raw, "direct {version:?} row {i}");
        }
    }
    Ok(())
}
