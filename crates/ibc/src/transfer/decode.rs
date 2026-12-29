//! JSON input for classic ICS-20. Validation of amounts and traces follows
//! decoding, so keep the original strings and distinguish a nil message.
use crate::IbcGo;
use alloc::{format, string::String};
use core::{fmt, mem};
use cosmos_sdk_json::decode::{Kind, Value, ascii_field_index, parse, parse_first};

const FIELDS: [&str; 5] = ["denom", "amount", "sender", "receiver", "memo"];

/// The five strings in a decoded `FungibleTokenPacketData`, before any
/// validation, alias conversion, forwarding or callback processing.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct DecodedPacketData {
    /// Full token path.
    pub denom: String,
    /// Quantity as written by the sender.
    pub amount: String,
    /// Sender on the source chain.
    pub sender: String,
    /// Receiver on the destination chain.
    pub receiver: String,
    /// Optional middleware instructions.
    pub memo: String,
}

impl DecodedPacketData {
    /// Take the strings in protobuf field order.
    #[must_use]
    pub fn into_fields(self) -> [String; 5] {
        [
            self.denom,
            self.amount,
            self.sender,
            self.receiver,
            self.memo,
        ]
    }

    fn from_fields([denom, amount, sender, receiver, memo]: [String; 5]) -> Self {
        Self {
            denom,
            amount,
            sender,
            receiver,
            memo,
        }
    }
}

/// Error before transfer validation or application-specific wrapping.
#[derive(Debug, Eq, PartialEq)]
pub enum PacketJsonError {
    /// Syntax or type error, as reported by the active decoder.
    Invalid(String),
    /// Unknown JSON key. Keep it unquoted until the application renders it.
    UnknownField(IbcGo, String),
}

impl PacketJsonError {
    /// Return the Go diagnostic. Supply the application's equivalent of
    /// `strconv.Quote` for unknown field names.
    #[must_use]
    pub fn go_message(&self, quote: impl FnOnce(&str) -> String) -> String {
        match self {
            Self::Invalid(message) => message.clone(),
            Self::UnknownField(IbcGo::V8, name) => {
                format!(
                    "unknown field {} in types.FungibleTokenPacketData",
                    quote(name)
                )
            }
            Self::UnknownField(IbcGo::V10, name) => format!("json: unknown field {}", quote(name)),
        }
    }
}

impl fmt::Display for PacketJsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.go_message(|name| format!("{name:?}")))
    }
}

impl core::error::Error for PacketJsonError {}

impl IbcGo {
    /// Decode the JSON transfer payload with the active ibc-go codec.
    /// For v10, JSON null clears the message interface and returns
    /// `Ok(None)`. For v8, it leaves an empty message.
    ///
    /// # Errors
    ///
    /// Fails on invalid JSON, unknown fields or field type mismatches.
    pub fn decode_packet_json(
        self,
        raw: &[u8],
    ) -> Result<Option<DecodedPacketData>, PacketJsonError> {
        match self {
            Self::V8 => decode_module_json(raw).map(Some),
            Self::V10 => decode_struct(self, raw),
        }
    }

    /// Unmarshal with Go's encoding/json into a concrete transfer
    /// struct. Used by middleware such as Osmosis's Wasm hooks. V8
    /// ignores unrelated fields, while v10 disallows them.
    ///
    /// # Errors
    ///
    /// Fails on invalid JSON, invalid fields or incompatible types.
    pub fn decode_packet_struct(self, raw: &[u8]) -> Result<DecodedPacketData, PacketJsonError> {
        Ok(decode_struct(self, raw)?.unwrap_or_default())
    }
}

fn wrong_type(kind: &Kind, target: &str) -> PacketJsonError {
    PacketJsonError::Invalid(format!(
        "json: cannot unmarshal {} into Go value of type {target}",
        kind.type_name()
    ))
}

/// Decode one JSON value with the protobuf module codec. Both v8 and
/// v10 packet-forward middleware use this entry point. A packet the
/// middleware cannot decode may still be accepted by the transfer app.
///
/// # Errors
///
/// Rejects invalid input, unknown keys and non-string field values.
pub fn decode_module_json(raw: &[u8]) -> Result<DecodedPacketData, PacketJsonError> {
    // jsonpb reads one value into map[string]json.RawMessage. A duplicate
    // replaces the whole raw value, even when the last occurrence is null.
    // Unpack only the final instances, in protobuf field order, then report
    // unknown keys. A fixed array keeps the work linear in the member count.
    let mut root = parse_first(raw).map_err(PacketJsonError::Invalid)?;
    let members = match &mut root.kind {
        Kind::Null => return Ok(DecodedPacketData::default()),
        Kind::Object(members) => members,
        other => return Err(wrong_type(other, "map[string]json.RawMessage")),
    };
    let mut last: [Option<&mut Value>; 5] = [const { None }; 5];
    let mut unknown: Option<&str> = None;
    for (name, value) in members {
        if let Some(index) = FIELDS.iter().position(|&key| name == key) {
            last[index] = Some(value);
        } else if unknown.is_none_or(|prev| name.as_str() < prev) {
            unknown = Some(name);
        }
    }
    let mut fields: [String; 5] = Default::default();
    for (index, value) in last.into_iter().enumerate() {
        let Some(value) = value else { continue };
        match &mut value.kind {
            Kind::Null => {}
            Kind::String(text) => fields[index] = mem::take(text),
            other => return Err(wrong_type(other, "string")),
        }
    }
    if let Some(name) = unknown {
        return Err(PacketJsonError::UnknownField(IbcGo::V8, name.into()));
    }
    Ok(DecodedPacketData::from_fields(fields))
}

// v10 uses encoding/json with DisallowUnknownFields on a struct alias.
// Check all syntax first, then apply members in order. Null has no effect
// on a string field. An earlier type error survives later assignments.
fn decode_struct(host: IbcGo, raw: &[u8]) -> Result<Option<DecodedPacketData>, PacketJsonError> {
    let mut root = parse(raw).map_err(PacketJsonError::Invalid)?;
    let members = match &mut root.kind {
        Kind::Null => return Ok(None),
        Kind::Object(members) => members,
        other => {
            let target = match host {
                IbcGo::V8 => "types.FungibleTokenPacketData",
                IbcGo::V10 => "types.ftpdAlias",
            };
            return Err(wrong_type(other, target));
        }
    };
    let mut fields: [String; 5] = Default::default();
    for (name, value) in members {
        let Some(index) = ascii_field_index(name, FIELDS) else {
            if host == IbcGo::V8 {
                continue;
            }
            return Err(PacketJsonError::UnknownField(host, mem::take(name)));
        };
        match &mut value.kind {
            Kind::Null => {}
            Kind::String(text) => fields[index] = mem::take(text),
            other => {
                let target = match host {
                    IbcGo::V8 => "FungibleTokenPacketData",
                    IbcGo::V10 => "ftpdAlias",
                };
                return Err(PacketJsonError::Invalid(format!(
                    "json: cannot unmarshal {} into Go struct field {target}.{} of type string",
                    other.type_name(),
                    FIELDS[index]
                )));
            }
        }
    }
    Ok(Some(DecodedPacketData::from_fields(fields)))
}
