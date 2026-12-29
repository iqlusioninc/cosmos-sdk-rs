//! ICS-02 client authorization in the ibc-go client keeper.

use crate::IbcGo;
use alloc::collections::BTreeSet;
use core::fmt;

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
