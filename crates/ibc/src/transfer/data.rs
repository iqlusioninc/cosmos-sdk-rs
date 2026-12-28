//! ICS-20 JSON sent over classic channels. The bytes are committed verbatim.
use crate::IbcGo;
use alloc::vec::Vec;
use cosmos_sdk_json::{encode_sorted_string, encode_string};

/// Borrowed fields of Go's `FungibleTokenPacketData`. The wire codec preserves
/// Go strings, which may contain individual invalid UTF-8 bytes. Applications
/// validate addresses, amounts and denominations before building the packet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PacketData<'a> {
    /// Full path, including any transfer hops.
    pub denom: &'a [u8],
    /// Decimal token quantity.
    pub amount: &'a [u8],
    /// Sender on the source chain.
    pub sender: &'a [u8],
    /// Receiver on the destination chain.
    pub receiver: &'a [u8],
    /// Optional memo after any middleware rewrites.
    pub memo: &'a [u8],
}

impl PacketData<'_> {
    /// Marshal the struct directly in protobuf field order. Osmosis's
    /// callback middleware uses this after removing its local instructions.
    #[must_use]
    pub fn marshal_json(&self) -> Vec<u8> {
        encode(
            [
                ("denom", self.denom),
                ("amount", self.amount),
                ("sender", self.sender),
                ("receiver", self.receiver),
                ("memo", self.memo),
            ],
            encode_string,
        )
    }
}

impl IbcGo {
    /// Bytes produced by `FungibleTokenPacketData.GetBytes`. v8 sorts
    /// decoded JSON keys. v10 marshals the struct in field order.
    #[must_use]
    pub fn packet_bytes(self, data: &PacketData<'_>) -> Vec<u8> {
        match self {
            Self::V8 => encode(
                [
                    ("amount", data.amount),
                    ("denom", data.denom),
                    ("memo", data.memo),
                    ("receiver", data.receiver),
                    ("sender", data.sender),
                ],
                encode_sorted_string,
            ),
            Self::V10 => data.marshal_json(),
        }
    }
}

fn encode(fields: [(&str, &[u8]); 5], quote: fn(&mut Vec<u8>, &[u8])) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(b'{');
    for (key, value) in fields {
        if value.is_empty() {
            continue;
        }
        if out.len() > 1 {
            out.push(b',');
        }
        out.push(b'"');
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(b"\":");
        quote(&mut out, value);
    }
    out.push(b'}');
    out
}
