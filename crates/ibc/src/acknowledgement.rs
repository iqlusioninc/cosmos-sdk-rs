//! Classic ICS-04 acknowledgements. Commit these exact bytes, including
//! the JSON escaping and standard padded base64 used by ibc-go.

mod decode;
pub use decode::{DecodedResponse, decode_json};

use crate::IbcGo;
use alloc::{format, string::String, vec::Vec};
use base64::{Engine as _, engine::general_purpose::STANDARD};

/// The oneof field of a decoded classic acknowledgement. Keep the
/// distinction between a nil result, a present empty slice and no field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response<'a> {
    /// No response field.
    Empty,
    /// Success bytes. A nil slice is encoded as JSON null.
    Result(Option<&'a [u8]>),
    /// Application-defined Go string, including arbitrary bytes.
    Error(&'a [u8]),
}

impl Response<'_> {
    /// The keeper's Success method checks only the wrapper type.
    /// Callers apply any application-specific validation separately.
    #[must_use]
    pub const fn success(self) -> bool {
        matches!(self, Self::Result(_))
    }

    /// Exact bytes from the ICS-20 module codec's `MustMarshalJSON`.
    #[must_use]
    pub fn marshal_json(self) -> Vec<u8> {
        match self {
            Self::Empty => b"{}".to_vec(),
            Self::Result(None) => br#"{"result":null}"#.to_vec(),
            Self::Result(Some(data)) => result(data),
            Self::Error(message) => encode_error(message, cosmos_sdk_json::encode_string),
        }
    }

    /// Channel commitment bytes. The v8 JSON sort pass can change
    /// how replacement characters are written in an error message.
    #[must_use]
    pub fn acknowledgement(self, version: IbcGo) -> Vec<u8> {
        match (version, self) {
            (IbcGo::V8, Self::Error(message)) => {
                encode_error(message, cosmos_sdk_json::encode_sorted_string)
            }
            _ => self.marshal_json(),
        }
    }
}

/// Standard ICS-20 success acknowledgement for the single byte 0x01.
pub const SUCCESS: &[u8] = br#"{"result":"AQ=="}"#;

/// Serialize a result after the application chooses the response bytes.
/// A nil result and an absent acknowledgement are separate application states.
#[must_use]
pub fn result(data: &[u8]) -> Vec<u8> {
    let mut json = String::from(r#"{"result":""#);
    STANDARD.encode_string(data, &mut json);
    json.push_str(r#""}"#);
    json.into_bytes()
}

const DETAILS: &str = "error handling packet: see events for details";

/// Classic ABCI acknowledgement. The error log and codespace are omitted.
#[must_use]
pub fn error(code: u32) -> Vec<u8> {
    format!(r#"{{"error":"ABCI code: {code}: {DETAILS}"}}"#).into_bytes()
}

/// Preserve the codespace for applications that use the SDK's
/// `NewErrorAcknowledgementWithCodespace` constructor. Both encodings
/// exist within the same ibc-go releases.
#[must_use]
pub fn error_with_codespace(version: IbcGo, codespace: &[u8], code: u32) -> Vec<u8> {
    let mut message = b"ABCI error: ".to_vec();
    message.extend_from_slice(codespace);
    message.extend_from_slice(format!("/{code}: {DETAILS}").as_bytes());
    error_text(version, &message)
}

/// Serialize application error bytes. The v8 sort pass normalizes
/// invalid UTF-8 to replacement runes. The v10 encoder leaves their
/// JSON escapes intact. These equivalent strings commit to different bytes.
#[must_use]
pub fn error_text(version: IbcGo, message: &[u8]) -> Vec<u8> {
    Response::Error(message).acknowledgement(version)
}

fn encode_error(message: &[u8], encode: fn(&mut Vec<u8>, &[u8])) -> Vec<u8> {
    let mut json = br#"{"error":"#.to_vec();
    encode(&mut json, message);
    json.push(b'}');
    json
}
