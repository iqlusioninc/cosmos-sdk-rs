//! ICS-02 client identifiers and authorization in the ibc-go client keeper.

mod recovery;

use crate::IbcGo;
use alloc::{collections::BTreeSet, format, string::String};
use core::fmt;
pub use recovery::{RecoveryError, RecoveryIdError};

/// The keeper recognizes this client without a sequence suffix.
pub const LOCALHOST_CLIENT_ID: &str = "09-localhost";

/// Errors returned by ibc-go's `ParseClientIdentifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentifierError<'a> {
    /// The complete identifier fails `IsClientIDFormat`.
    Format(&'a str),
    /// The decimal suffix matches the format but exceeds a u64.
    Sequence(&'a str),
}

impl fmt::Display for IdentifierError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format(id) => write!(
                f,
                "invalid client identifier {id} is not in format: `{{client-type}}-{{N}}`: invalid identifier"
            ),
            Self::Sequence(n) => write!(
                f,
                "failed to parse client identifier sequence: \
                 strconv.ParseUint: parsing \"{n}\": value out of range"
            ),
        }
    }
}

fn split_identifier(id: &str) -> Option<(&str, &str)> {
    let (kind, n) = id.rsplit_once('-')?;
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    (kind.starts_with(word)
        && kind.ends_with(word)
        && kind.chars().all(|c| word(c) || c == '-')
        && (1..=20).contains(&n.len())
        && n.bytes().all(|b| b.is_ascii_digit()))
    .then_some((kind, n))
}

/// `IsClientIDFormat` checks spelling alone. It accepts 20-digit
/// sequences above `u64::MAX` and excludes the localhost sentinel.
#[must_use]
pub fn is_identifier_format(id: &str) -> bool {
    split_identifier(id).is_some()
}

/// Split an ibc-go client ID into its borrowed type and sequence number.
/// The keeper accepts leading zeroes. Use the original ID for key lookups.
///
/// # Errors
/// Returns [`IdentifierError::Format`] for invalid spelling or
/// [`IdentifierError::Sequence`] for a well-formed suffix above `u64::MAX`.
pub fn parse_identifier(id: &str) -> Result<(&str, u64), IdentifierError<'_>> {
    if id == LOCALHOST_CLIENT_ID {
        return Ok((id, 0));
    }
    let (kind, n) = split_identifier(id).ok_or(IdentifierError::Format(id))?;
    let sequence = go_compat_strconv::parse_uint(n.as_bytes(), 10, 64)
        .map_err(|_| IdentifierError::Sequence(n))?;
    Ok((kind, sequence))
}

/// Format the ID issued by the keeper for a new client.
#[must_use]
pub fn format_identifier(kind: &str, sequence: u64) -> String {
    format!("{kind}-{sequence}")
}

/// Store key for the client module parameters.
pub const PARAMS_KEY: &[u8] = b"clientParams";
/// The wildcard is effective only as the sole entry.
pub const ALLOW_ALL_CLIENTS: &str = "*";
/// Maximum number of allowed clients when updating v10 parameters.
pub const MAX_CLIENTS_V10: usize = 200;

/// First failure in the keeper's parameter validation order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientError<'a> {
    /// The list exceeds the v10 length limit.
    TooMany,
    /// Other entries were supplied with the wildcard.
    MixedWildcard,
    /// The entry at this zero-based index is empty or all whitespace.
    Blank(usize),
    /// The first repeated type, with its original spelling.
    Duplicate(&'a str),
}

impl fmt::Display for ClientError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMany => write!(
                f,
                "allowed clients length must not exceed {MAX_CLIENTS_V10} items"
            ),
            Self::MixedWildcard => write!(
                f,
                "allow list must have only one element because the allow all clients wildcard ({ALLOW_ALL_CLIENTS}) is present"
            ),
            Self::Blank(index) => write!(f, "client type {index} cannot be blank"),
            Self::Duplicate(name) => write!(f, "duplicate client type: {name}"),
        }
    }
}

impl core::error::Error for ClientError<'_> {}

impl IbcGo {
    /// Check a proposed `Params.AllowedClients` update.
    ///
    /// # Errors
    /// Returns the first list or entry error for the selected release.
    pub fn validate_clients(self, clients: &[impl AsRef<str>]) -> Result<(), ClientError<'_>> {
        if self == Self::V10 && clients.len() > MAX_CLIENTS_V10 {
            return Err(ClientError::TooMany);
        }
        if clients.len() > 1 && clients.iter().any(|s| s.as_ref() == ALLOW_ALL_CLIENTS) {
            return Err(ClientError::MixedWildcard);
        }
        let mut seen = BTreeSet::new();
        for (index, name) in clients.iter().enumerate() {
            let name = name.as_ref();
            if name.trim().is_empty() {
                return Err(ClientError::Blank(index));
            }
            if !seen.insert(name) {
                return Err(ClientError::Duplicate(name));
            }
        }
        Ok(())
    }
}

/// `Params.IsAllowedClient` checks the stored list without revalidating it.
/// Only the blank check trims whitespace. Membership compares the full type.
#[must_use]
pub fn is_allowed_client(clients: &[impl AsRef<str>], client_type: &str) -> bool {
    if client_type.trim().is_empty() {
        return false;
    }
    matches!(clients, [only] if only.as_ref() == ALLOW_ALL_CLIENTS)
        || clients.iter().any(|s| s.as_ref() == client_type)
}
