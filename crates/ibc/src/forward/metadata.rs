//! Typed packet-forward metadata, after the receive middleware's map check.
use alloc::{format, string::String, vec::Vec};
use cosmos_sdk_json::decode::{Kind, Value};

use super::MemoRules;

/// Fields of the Go middleware's `ForwardMetadata` before validation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForwardMetadata {
    /// Destination account, interpreted on the next chain.
    pub receiver: String,
    /// Outgoing port.
    pub port: String,
    /// Outgoing channel.
    pub channel: String,
    /// Relative duration in nanoseconds, before the keeper supplies defaults.
    pub timeout: i64,
    /// Distinguishes an explicit zero from the keeper's default.
    pub retries: Option<u8>,
    /// The next memo, if present. An upstream marshal error is observed
    /// only when forwarding, after the keeper has validated the route.
    pub next: Option<Result<Vec<u8>, String>>,
}

// Go folds JSON field names with Unicode SimpleFold. All names here are
// ASCII. Only the long s and Kelvin sign fold into ASCII from outside it.
fn field_is(key: &str, name: &str) -> bool {
    if key.is_ascii() {
        return key.eq_ignore_ascii_case(name);
    }
    key.chars()
        .map(|ch| match ch {
            'ſ' => 's',
            'K' => 'k',
            other => other.to_ascii_lowercase(),
        })
        .eq(name.chars())
}

fn field_error(value: &str, field: &str, ty: &str) -> String {
    format!(
        "json: cannot unmarshal {value} into Go struct field ForwardMetadata.forward.{field} of type {ty}"
    )
}

fn string_field(field: &mut String, name: &str, value: &Kind, saved: &mut Option<String>) {
    match value {
        Kind::String(text) => field.clone_from(text),
        Kind::Null => {}
        other => {
            saved.get_or_insert_with(|| field_error(other.type_name(), name, "string"));
        }
    }
}

impl MemoRules {
    /// Decode `PacketMetadata` using the same bytes that produced `root`.
    /// Call [`super::forward_field`] first to check the exact routing key.
    /// The second pass accepts case variants, merges repeated objects and
    /// clears pointer fields on null. It can yield a nil forward pointer.
    ///
    /// # Errors
    /// A custom unmarshal error (duration) takes priority over any earlier
    /// saved type error, just as it does in Go's encoding/json.
    pub fn decode_metadata(
        self,
        root: &Value,
        source: &[u8],
    ) -> Result<Option<ForwardMetadata>, String> {
        let members = match &root.kind {
            Kind::Object(fields) => fields,
            Kind::Null => return Ok(None),
            other => {
                return Err(format!(
                    "json: cannot unmarshal {} into Go value of type types.PacketMetadata",
                    other.type_name(),
                ));
            }
        };
        let mut route = None;
        let mut saved = None;
        for (key, value) in members {
            if !field_is(key, "forward") {
                continue;
            }
            match &value.kind {
                Kind::Null => route = None,
                Kind::Object(fields) => {
                    let metadata = route.get_or_insert_with(ForwardMetadata::default);
                    self.merge_fields(metadata, fields, source, &mut saved)?;
                }
                other => {
                    saved.get_or_insert_with(|| format!(
                        "json: cannot unmarshal {} into Go struct field PacketMetadata.forward of type types.ForwardMetadata",
                        other.type_name()
                    ));
                }
            }
        }
        saved.map_or(Ok(route), Err)
    }

    fn merge_fields(
        self,
        route: &mut ForwardMetadata,
        members: &[(String, Value)],
        source: &[u8],
        saved: &mut Option<String>,
    ) -> Result<(), String> {
        for (key, value) in members {
            if field_is(key, "receiver") {
                string_field(&mut route.receiver, "receiver", &value.kind, saved);
            } else if field_is(key, "port") {
                string_field(&mut route.port, "port", &value.kind, saved);
            } else if field_is(key, "channel") {
                string_field(&mut route.channel, "channel", &value.kind, saved);
            } else if field_is(key, "timeout") {
                route.timeout = self.duration(value)?;
            } else if field_is(key, "retries") {
                match &value.kind {
                    Kind::Null => route.retries = None,
                    Kind::Number(lit) => match lit.parse::<u8>() {
                        Ok(n) => route.retries = Some(n),
                        Err(_) => {
                            saved.get_or_insert_with(|| {
                                field_error(&format!("number {lit}"), "retries", "uint8")
                            });
                        }
                    },
                    other => {
                        saved.get_or_insert_with(|| {
                            field_error(other.type_name(), "retries", "uint8")
                        });
                    }
                }
            } else if field_is(key, "next") {
                route.next = self.next_memo(value, source).transpose();
            }
        }
        Ok(())
    }
}
