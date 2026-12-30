//! Proto3 fields shared by IBC keepers that persist borrowed data.
use alloc::vec::Vec;
use prost::encoding::{WireType, encode_key, encode_varint};

/// Go strings and packet payloads are length-delimited bytes.
pub(crate) fn field(number: u32, value: &[u8], out: &mut Vec<u8>) {
    if !value.is_empty() {
        encode_key(number, WireType::LengthDelimited, out);
        encode_varint(value.len() as u64, out);
        out.extend_from_slice(value);
    }
}

pub(crate) fn number(tag: u32, value: u64, out: &mut Vec<u8>) {
    if value != 0 {
        encode_key(tag, WireType::Varint, out);
        encode_varint(value, out);
    }
}
