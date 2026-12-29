//! JSON transfer input at the two ibc-go entry points.
use cosmos_sdk_ibc::IbcGo;

use cosmos_sdk_ibc::transfer::{DecodedPacketData, PacketJsonError, decode_module_json};

fn outcome(result: Result<Option<DecodedPacketData>, PacketJsonError>) -> String {
    match result {
        Ok(Some(data)) => {
            let fields = data.into_fields().map(hex::encode);
            format!("{}\tok", fields.join("\t"))
        }
        Ok(None) => "nil".to_owned(),
        Err(err) => format!("err\t{}", hex::encode(err.to_string())),
    }
}

#[test]
fn packet_json_matches_the_executing_go_decoder() -> Result<(), String> {
    const MODULE: &str = include_str!("packet-json-v8.tsv");
    const STRUCT: &str = include_str!("packet-struct-v8.tsv");
    const TRANSFER: &str = include_str!("packet-json-v10.tsv");
    for cases in [MODULE, STRUCT, TRANSFER] {
        assert_eq!(cases.lines().count(), 72);
    }
    for (line, ((m, s), t)) in MODULE
        .lines()
        .zip(STRUCT.lines())
        .zip(TRANSFER.lines())
        .enumerate()
    {
        let (raw, module) = m.split_once('\t').ok_or("missing packet outcome")?;
        let (v8_raw, structure) = s.split_once('\t').ok_or("missing struct outcome")?;
        let (v10_raw, transfer) = t.split_once('\t').ok_or("missing transfer outcome")?;
        assert_eq!(raw, v8_raw);
        assert_eq!(raw, v10_raw);
        let raw = hex::decode(raw).map_err(|err| err.to_string())?;
        assert_eq!(
            outcome(decode_module_json(&raw).map(Some)),
            module,
            "jsonpb {line}"
        );
        assert_eq!(
            outcome(IbcGo::V8.decode_packet_json(&raw)),
            module,
            "transfer v8 {line}"
        );
        assert_eq!(
            outcome(IbcGo::V10.decode_packet_json(&raw)),
            transfer,
            "transfer v10 {line}"
        );
        assert_eq!(
            outcome(IbcGo::V8.decode_packet_struct(&raw).map(Some)),
            structure,
            "struct v8 {line}"
        );
        // Only a populated interface can be cleared. A concrete struct
        // keeps its empty string fields instead.
        let concrete = if transfer == "nil" {
            "\t\t\t\t\tok"
        } else {
            transfer
        };
        assert_eq!(
            outcome(IbcGo::V10.decode_packet_struct(&raw).map(Some)),
            concrete,
            "struct v10 {line}"
        );
    }
    Ok(())
}

#[test]
fn unknown_field_rendering_uses_the_applications_go_quote() -> Result<(), String> {
    let raw = br#"{"\u0007":1}"#;
    for (host, want) in [
        (
            IbcGo::V8,
            r#"unknown field "\a" in types.FungibleTokenPacketData"#,
        ),
        (IbcGo::V10, r#"json: unknown field "\a""#),
    ] {
        let err = host.decode_packet_json(raw).err().ok_or("missing error")?;
        let message = err.go_message(|name| {
            assert_eq!(name, "\u{7}");
            String::from(r#""\a""#)
        });
        assert_eq!(message, want);
    }
    Ok(())
}
