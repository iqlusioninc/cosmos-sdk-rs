//! Check classic ICS-20 validation against the pinned Go applications.
#![cfg(feature = "sdk-math")]

use cosmos_sdk_ibc::{
    IbcGo,
    transfer::{DenomError, TransferError},
};
use std::error::Error;

fn decode(s: &str) -> Result<String, Box<dyn Error>> {
    Ok(String::from_utf8(
        hex::decode(s).map_err(|_| "invalid hex")?,
    )?)
}

#[test]
fn validates_amount_then_parties_then_denom_in_go_order() -> Result<(), Box<dyn Error>> {
    for (host, rows) in [
        (IbcGo::V8, include_str!("transfer-check-v8.tsv")),
        (IbcGo::V10, include_str!("transfer-check-v10.tsv")),
    ] {
        assert_eq!(rows.lines().count(), 84);
        for (i, line) in rows.lines().enumerate() {
            let fields: Vec<_> = line.split('\t').collect();
            let [amount, sender, receiver, denom, parsed, space, code, log] = fields.as_slice()
            else {
                return Err("invalid packet validation row".into());
            };
            let result = host.validate_transfer_packet(
                &decode(denom)?,
                &decode(amount)?,
                &decode(sender)?,
                &decode(receiver)?,
            );
            let actual = match result {
                Ok(value) => {
                    assert_eq!(value.to_string(), *parsed);
                    ("ok", "0", String::from("-"))
                }
                Err(e) => {
                    let (module, number, suffix) = match &e {
                        TransferError::InvalidAmount(_) => {
                            assert_eq!(*parsed, "-");
                            ("transfer", "5", "invalid token amount")
                        }
                        TransferError::NonPositive(value) => {
                            assert_eq!(value.to_string(), *parsed);
                            ("transfer", "5", "invalid token amount")
                        }
                        TransferError::BlankSender | TransferError::BlankReceiver => {
                            ("ibc", "5", "invalid address")
                        }
                        TransferError::Denom(DenomError::BlankBase) => (
                            "transfer",
                            "3",
                            "invalid denomination for cross-chain transfer",
                        ),
                        TransferError::Denom(DenomError::InvalidHop(_)) => {
                            ("host", "2", "invalid identifier")
                        }
                    };
                    (module, number, hex::encode(format!("{e}: {suffix}")))
                }
            };
            assert_eq!(actual, (*space, *code, log.to_string()), "{host:?} row {i}");
        }
    }
    Ok(())
}
