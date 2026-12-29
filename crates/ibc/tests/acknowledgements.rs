//! Compare the serialized bytes hashed into ICS-04 commitments.
use cosmos_sdk_ibc::{IbcGo, acknowledgement};
use std::error::Error;

#[test]
fn classic_acknowledgements_match_ibc_go() -> Result<(), Box<dyn Error>> {
    check(IbcGo::V8, include_str!("acknowledgements-v8.tsv"))?;
    check(IbcGo::V10, include_str!("acknowledgements-v10.tsv"))
}

fn check(version: IbcGo, rows: &str) -> Result<(), Box<dyn Error>> {
    assert_eq!(rows.lines().count(), 27);
    for row in rows.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [kind, input, code, encoded] = fields.as_slice() else {
            return Err("invalid acknowledgement row".into());
        };
        let input = hex::decode(input).map_err(|_| "invalid input hex")?;
        let code = code.parse::<u32>()?;
        let actual = match *kind {
            "result" => acknowledgement::result(&input),
            "text" => acknowledgement::error_text(version, &input),
            "code" => acknowledgement::error(code),
            "space" => acknowledgement::error_with_codespace(version, &input, code),
            _ => return Err("invalid acknowledgement kind".into()),
        };
        assert_eq!(
            actual,
            hex::decode(encoded).map_err(|_| "invalid result hex")?,
            "{row}"
        );
    }
    Ok(())
}

#[test]
fn ics20_success_is_the_standard_single_byte_result() {
    assert_eq!(acknowledgement::SUCCESS, acknowledgement::result(&[1]));
}

#[test]
fn channel_and_transfer_codec_bytes_match_both_keepers() -> Result<(), Box<dyn Error>> {
    use acknowledgement::Response;

    for (host, rows) in [
        (IbcGo::V8, include_str!("ack-codec-v8.tsv")),
        (IbcGo::V10, include_str!("ack-codec-v10.tsv")),
    ] {
        assert_eq!(rows.lines().count(), 12);
        for row in rows.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [kind, data, success, codec, committed] = fields.as_slice() else {
                return Err("invalid codec row".into());
            };
            let data = hex::decode(data).map_err(|_| "invalid input hex")?;
            let response = match *kind {
                "empty" => Response::Empty,
                "nil" => Response::Result(None),
                "result" => Response::Result(Some(&data)),
                "error" => Response::Error(&data),
                _ => return Err("unknown response type".into()),
            };
            assert_eq!(response.success(), success.parse::<bool>()?, "{row}");
            assert_eq!(hex::encode(response.marshal_json()), *codec, "{row}");
            assert_eq!(
                hex::encode(response.acknowledgement(host)),
                *committed,
                "{row}"
            );
        }
    }
    Ok(())
}
