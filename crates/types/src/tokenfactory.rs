//! Token factory denominations used by Gaia and Osmosis.
//!
//! The factory module supplies the framing and size limits. Applications
//! supply the SDK's denomination rules and check creator addresses with
//! their own account codec. A creator and the current admin can differ.

pub mod authority;
pub mod force;
pub mod register;
pub mod supply;

use alloc::string::String;

use crate::{DenomError, DenomRules};

/// Maximum bytes in a new token's subdenomination.
pub const SUBDENOM_BYTES_MAX: usize = 44;
/// Maximum bytes in the Bech32 creator of a new token.
pub const CREATOR_BYTES_MAX: usize = 75;

/// First error in the factory module's denomination constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The subdenomination exceeds [`SUBDENOM_BYTES_MAX`].
    SubdenomTooLong,
    /// The creator exceeds [`CREATOR_BYTES_MAX`].
    CreatorTooLong,
    /// The creator contains the delimiter.
    InvalidCreator,
    /// The complete denomination fails the selected SDK's validation.
    InvalidDenom(DenomError),
}

/// Build a denomination from an already authenticated creator. Preserve
/// the subdenomination's bytes, including embedded slashes.
///
/// # Errors
/// Returns the first error in Go `GetTokenDenom` order.
pub fn create(rules: DenomRules, creator: &str, subdenom: &str) -> Result<String, Error> {
    if subdenom.len() > SUBDENOM_BYTES_MAX {
        return Err(Error::SubdenomTooLong);
    }
    if creator.len() > CREATOR_BYTES_MAX {
        return Err(Error::CreatorTooLong);
    }
    if creator.contains('/') {
        return Err(Error::InvalidCreator);
    }
    let denom = alloc::format!("factory/{creator}/{subdenom}");
    rules.validate(&denom).map_err(Error::InvalidDenom)?;
    Ok(denom)
}

/// Split a validated denomination for the caller's creator address check.
/// The creation-time length limits do not apply to existing denominations.
/// Returns `None` for a missing prefix, creator or subdenomination separator.
#[must_use]
pub fn parts(denom: &str) -> Option<(&str, &str)> {
    let (creator, subdenom) = denom.strip_prefix("factory/")?.split_once('/')?;
    (!creator.is_empty()).then_some((creator, subdenom))
}
