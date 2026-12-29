//! Denomination checks performed by classic ICS-20 packet validation.

use super::Trace;
use crate::{IbcGo, host::Identifier};
use alloc::{borrow::Cow, format, string::String};
use core::fmt;

/// Applications attach the SDK error for the indicated module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DenomError {
    /// Transfer module, invalid denomination.
    BlankBase,
    /// Host module, invalid identifier. The string includes the hop context.
    InvalidHop(String),
}

impl fmt::Display for DenomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlankBase => f.write_str("base denomination cannot be blank"),
            Self::InvalidHop(reason) => f.write_str(reason),
        }
    }
}

impl core::error::Error for DenomError {}

impl IbcGo {
    /// Parse and validate the original denomination in a transfer packet.
    /// This allows base denominations with slashes and applies the host
    /// identifier rules only to recognized path components.
    ///
    /// # Errors
    /// Returns a blank base before any invalid hop, then checks each port
    /// before its channel, from left to right.
    pub fn validate_transfer_denom(self, raw: &str) -> Result<Trace<'_>, DenomError> {
        self.validate_transfer_denom_with(raw, |id| Cow::Borrowed(id.as_bytes()))
    }

    /// Like [`Self::validate_transfer_denom`] for applications with an escaped
    /// representation of Go strings. Supply the original bytes of each ID.
    ///
    /// # Errors
    /// Returns the same ordered failure as [`Self::validate_transfer_denom`].
    pub fn validate_transfer_denom_with<'a>(
        self,
        raw: &'a str,
        mut bytes: impl FnMut(&'a str) -> Cow<'a, [u8]>,
    ) -> Result<Trace<'a>, DenomError> {
        let trace = self.parse_denom(raw);
        let base = match self {
            Self::V8 => raw.rsplit('/').next().unwrap_or_default(),
            Self::V10 => trace.base,
        };
        if base.trim().is_empty() {
            return Err(DenomError::BlankBase);
        }
        for (i, (port, channel)) in trace.hops().enumerate() {
            for (kind, label, id) in [
                (Identifier::Port, "port", port),
                (Identifier::Channel, "channel", channel),
            ] {
                self.validate_identifier(kind, &bytes(id))
                    .map_err(|error| {
                        let reason = error.log(id);
                        let log = match self {
                            Self::V8 => {
                                format!("invalid {label} ID at position {}: {reason}", i * 2)
                            }
                            Self::V10 => format!(
                                "invalid trace: invalid hop source {label} ID {id}: {reason}"
                            ),
                        };
                        DenomError::InvalidHop(log)
                    })?;
            }
        }
        Ok(trace)
    }
}
