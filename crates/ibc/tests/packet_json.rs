//! JSON transfer input at the two ibc-go entry points.
use cosmos_sdk_ibc::IbcGo;

#[test]
fn packet_json_matches_the_executing_go_decoder() -> Result<(), String> {
    for (host, cases) in [
        (IbcGo::V8, include_str!("packet-json-v8.tsv")),
        (IbcGo::V10, include_str!("packet-json-v10.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 72);
        for (line, row) in cases.lines().enumerate() {
            let (raw, want) = row.split_once('\t').ok_or("missing packet outcome")?;
            let raw = hex::decode(raw).map_err(|err| err.to_string())?;
            let got = match host.decode_packet_json(&raw) {
                Ok(Some(data)) => {
                    let fields = data.into_fields().map(hex::encode);
                    format!("{}\tok", fields.join("\t"))
                }
                Ok(None) => "nil".to_owned(),
                Err(err) => format!("err\t{}", hex::encode(err.to_string())),
            };
            assert_eq!(got, want, "{host:?} case {line}");
        }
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
