//! Check the ICS-20 validation results against the applications' packet types.
use cosmos_sdk_ibc::{IbcGo, transfer::DenomError};
use std::{borrow::Cow, error::Error};

#[test]
fn packet_denom_validation_matches_go() -> Result<(), Box<dyn Error>> {
    for (host, rows) in [
        (IbcGo::V8, include_str!("denom-check-v8.tsv")),
        (IbcGo::V10, include_str!("denom-check-v10.tsv")),
    ] {
        assert_eq!(rows.lines().count(), 73);
        for line in rows.lines() {
            let columns: Vec<_> = line.split('\t').collect();
            let [text, space, code, error] = columns.as_slice() else {
                return Err("invalid denom check row".into());
            };
            let raw = String::from_utf8(hex::decode(text).map_err(|_| "invalid denom hex")?)?;
            let (module, number, message) = match host.validate_transfer_denom(&raw) {
                Ok(trace) => {
                    assert_eq!(trace, host.parse_denom(&raw));
                    ("ok", "0", String::from("-"))
                }
                Err(e @ DenomError::BlankBase) => (
                    "transfer",
                    "3",
                    hex::encode(format!(
                        "{e}: invalid denomination for cross-chain transfer"
                    )),
                ),
                Err(e @ DenomError::InvalidHop(_)) => {
                    ("host", "2", hex::encode(format!("{e}: invalid identifier")))
                }
            };
            assert_eq!(module, *space, "{host:?} {raw}");
            assert_eq!(number, *code, "{host:?} {raw}");
            assert_eq!(message, *error, "{host:?} {raw}");
        }
    }
    Ok(())
}

// An adapter can use an escaped string for a byte that Rust UTF-8 cannot
// represent directly. The host length check still counts one byte.
#[test]
fn checks_use_original_identifier_byte_lengths() -> Result<(), Box<dyn Error>> {
    let result = IbcGo::V8.validate_transfer_denom_with("�/channel-1/foo", |id| {
        if id == "�" {
            Cow::Owned(vec![0xff])
        } else {
            Cow::Borrowed(id.as_bytes())
        }
    });
    let Err(DenomError::InvalidHop(text)) = result else {
        return Err("expected invalid port".into());
    };
    assert!(text.contains("invalid length: 1,"));
    Ok(())
}
