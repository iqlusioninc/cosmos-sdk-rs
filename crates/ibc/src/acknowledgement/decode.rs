//! Shared channel and transfer acknowledgement decoding.
use super::Response;
use alloc::{format, string::String, vec::Vec};
use core::mem;
use cosmos_sdk_json::decode::{Kind, bytes_value, parse_first};

/// An owned classic acknowledgement from either Go module codec.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecodedResponse {
    /// No oneof field was present.
    Empty,
    /// A present result wrapper. JSON null denotes a nil slice.
    Result(Option<Vec<u8>>),
    /// A present error wrapper, including an empty string.
    Error(String),
}

impl DecodedResponse {
    /// Borrow the decoded fields for encoding or success checks.
    #[must_use]
    pub fn as_response(&self) -> Response<'_> {
        match self {
            Self::Empty => Response::Empty,
            Self::Result(bytes) => Response::Result(bytes.as_deref()),
            Self::Error(text) => Response::Error(text.as_bytes()),
        }
    }
}

/// Decode one JSON value, like `SubModuleCdc` and `ModuleCdc`. The caller
/// checks canonical encoding and application validity separately. Each
/// member uses the final occurrence of its exact name. When both oneof
/// alternatives appear, apply result last, as in the existing Rust hosts.
/// Older Go modules may choose either order. Neither canonical form can
/// include both fields.
///
/// # Errors
/// Rejects malformed JSON, unknown fields and incompatible Go types.
pub fn decode_json(raw: &[u8]) -> Result<DecodedResponse, String> {
    let mut root = parse_first(raw)?;
    let crate::jsonpb::Fields {
        values: [response, error, result],
        unknown,
    } = crate::jsonpb::fields(&mut root, ["response", "error", "result"])?;
    if let Some(value) = response
        && !matches!(value.kind, Kind::Null)
    {
        return Err(value
            .kind
            .unmarshal_error("types.isAcknowledgement_Response"));
    }
    let mut out = DecodedResponse::Empty;
    if let Some(value) = error {
        out = DecodedResponse::Error(match &mut value.kind {
            Kind::Null => String::new(),
            Kind::String(text) => mem::take(text),
            kind => return Err(kind.unmarshal_error("string")),
        });
    }
    if let Some(value) = result {
        out = DecodedResponse::Result(bytes_value(value)?);
    }
    if let Some(name) = unknown {
        return Err(format!("unknown field {name:?} in types.Acknowledgement"));
    }
    Ok(out)
}
