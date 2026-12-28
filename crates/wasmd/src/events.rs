//! Contract event normalization and gas in wasmd v0.54.12 and v0.60.11.
//!
//! Meter the original strings before trimming or inserting SDK attributes.

use alloc::{format, string::String, vec::Vec};
use core::fmt;

/// The keeper's reason for rejecting a contract event, before SDK error wrapping.
#[derive(Debug, PartialEq, Eq)]
pub enum InvalidEvent<'a> {
    /// The trimmed event name has at most two UTF-8 bytes.
    ShortType(&'a str),
    /// The key is blank. The diagnostic includes the original value.
    EmptyKey(&'a str),
    /// Only the keeper can produce keys starting with an underscore.
    Reserved(&'a str),
}

impl fmt::Display for InvalidEvent<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShortType(name) => write!(f, "Event type too short: '{name}'"),
            Self::EmptyKey(value) => write!(f, "Empty attribute key. Value: {value}"),
            Self::Reserved(key) => {
                write!(f, "Attribute key starts with reserved prefix _: '{key}'")
            }
        }
    }
}

impl core::error::Error for InvalidEvent<'_> {}

/// Convert a custom contract event type to the SDK event name.
///
/// # Errors
/// Rejects names of at most two bytes after trimming.
pub fn custom_type(name: &str) -> Result<String, InvalidEvent<'_>> {
    let name = name.trim();
    if name.len() <= 2 {
        return Err(InvalidEvent::ShortType(name));
    }
    Ok(format!("wasm-{name}"))
}

/// Validate the entire event before exposing any attributes to the caller.
/// Attribute order, repeated keys and blank values are significant.
///
/// # Errors
/// Returns the first empty or reserved key in input order.
pub fn contract_attributes<'a>(
    contract: &'a str,
    fields: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<impl Iterator<Item = (&'a str, &'a str)>, InvalidEvent<'a>> {
    let mut attrs = Vec::new();
    attrs.push(("_contract_address", contract));
    for (key, value) in fields {
        let key = key.trim();
        if key.is_empty() {
            return Err(InvalidEvent::EmptyKey(value));
        }
        if key.starts_with('_') {
            return Err(InvalidEvent::Reserved(key));
        }
        attrs.push((key, value.trim()));
    }
    Ok(attrs.into_iter())
}

/// Default setup cost in SDK gas. Both keepers charge zero per message byte.
#[must_use]
pub const fn setup_cost(discount: bool) -> u64 {
    if discount { 2_000 } else { 60_000 }
}

#[derive(Default)]
struct Charges {
    fixed: u64,
    attribute_bytes: u64,
}

impl Charges {
    fn attributes<'a>(&mut self, attrs: impl IntoIterator<Item = (&'a str, &'a str)>) {
        for (key, value) in attrs {
            self.fixed += 10;
            self.attribute_bytes += key.len() as u64 + value.len() as u64;
        }
    }

    fn total(self) -> u64 {
        // The first 100 bytes are free once across all attribute lists.
        self.fixed + self.attribute_bytes.saturating_sub(100)
    }
}

/// SDK gas for the main attributes and all custom events in a contract response.
pub fn event_costs<'a, I>(
    attrs: impl IntoIterator<Item = (&'a str, &'a str)>,
    events: impl IntoIterator<Item = (&'a str, I)>,
) -> u64
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let mut charges = Charges::default();
    charges.attributes(attrs);
    for (name, fields) in events {
        charges.fixed += 20 + name.len() as u64;
        charges.attributes(fields);
    }
    charges.total()
}

/// SDK gas for a reply, including setup. Pass no events for an error reply.
/// The reply register charges event type bytes without the custom event fee.
pub fn reply_costs<'a, I>(discount: bool, events: impl IntoIterator<Item = (&'a str, I)>) -> u64
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let mut charges = Charges::default();
    for (name, fields) in events {
        charges.fixed += name.len() as u64;
        charges.attributes(fields);
    }
    setup_cost(discount) + charges.total()
}
