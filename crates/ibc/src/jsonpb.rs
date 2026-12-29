//! Shared jsonpb object decoding in the classic IBC module codecs.
use alloc::string::String;
use cosmos_sdk_json::decode::{Kind, Value};

pub(crate) struct Fields<'a, const N: usize> {
    pub(crate) values: [Option<&'a mut Value>; N],
    pub(crate) unknown: Option<&'a str>,
}

/// Go first decodes into map[string]json.RawMessage. A duplicate replaces
/// the entire preceding value, including when the last one is null. The
/// codec unpacks declared fields in protobuf order before reporting unknown
/// keys. Use the lexicographically first unknown key as in gogoproto 1.7.2.
pub(crate) fn fields<'a, const N: usize>(
    root: &'a mut Value,
    names: [&str; N],
) -> Result<Fields<'a, N>, String> {
    let mut result = Fields {
        values: [const { None }; N],
        unknown: None,
    };
    let members = match &mut root.kind {
        Kind::Null => return Ok(result),
        Kind::Object(members) => members,
        other => return Err(other.unmarshal_error("map[string]json.RawMessage")),
    };
    for (name, value) in members {
        if let Some(index) = names.iter().position(|&key| name == key) {
            result.values[index] = Some(value);
        } else if result.unknown.is_none_or(|prev| name.as_str() < prev) {
            result.unknown = Some(name);
        }
    }
    Ok(result)
}
