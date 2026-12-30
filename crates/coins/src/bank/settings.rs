//! The v0.46 keeper reads its send-enabled list for every coin. Newer
//! keepers use individual keys and read the default only once.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// The parameter lookup needed at this point in the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendParam<'a> {
    /// Read the default before consulting denomination keys.
    Default,
    /// Look up the first matching entry in the v0.46 parameter list.
    LegacyDenom(&'a str),
}

impl SendParam<'_> {
    /// Resolve this lookup against the parameter record read by the host.
    /// An explicit false overrides a true default. The default lookup
    /// ignores the deprecated list, even if it is still populated.
    #[must_use]
    pub fn resolve<'a>(
        self,
        default: bool,
        overrides: impl IntoIterator<Item = (&'a str, bool)>,
    ) -> bool {
        match self {
            Self::Default => default,
            Self::LegacyDenom(wanted) => overrides
                .into_iter()
                .find_map(|(denom, enabled)| (denom == wanted).then_some(enabled))
                .unwrap_or(default),
        }
    }
}

/// Read the send policy in keeper order and return the first disabled
/// denomination. Legacy parameter reads are metered separately for each
/// denomination, including duplicates. Never call the key lookup on that
/// SDK or read any settings for an empty request.
///
/// # Errors
/// Propagates the first failed parameter or override read.
pub fn first_disabled_for<'a, S: ?Sized, E>(
    sdk: SdkVersion,
    state: &mut S,
    denoms: impl IntoIterator<Item = &'a str>,
    mut read_params: impl FnMut(&mut S, SendParam<'a>) -> Result<bool, E>,
    read_override: impl FnMut(&mut S, &'a str) -> Result<Option<bool>, E>,
) -> Result<Option<&'a str>, E> {
    if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
        for denom in denoms {
            if !read_params(state, SendParam::LegacyDenom(denom))? {
                return Ok(Some(denom));
            }
        }
        return Ok(None);
    }
    first_disabled(
        state,
        denoms,
        |ctx| read_params(ctx, SendParam::Default),
        read_override,
    )
}

/// First denomination that the modern bank keeper disallows for sending.
///
/// Read parameters once for a nonempty request. Each denomination is
/// checked in input order until the first refusal. The caller supplies
/// the metered store reads or the corresponding authenticated queries.
/// Only an absent override inherits the default. Legacy v0.46 keeps
/// the entire list in a separate parameter subspace.
///
/// # Errors
///
/// Propagates an unavailable parameter or override without reading any
/// later denominations.
pub fn first_disabled<'a, S: ?Sized, E>(
    state: &mut S,
    denoms: impl IntoIterator<Item = &'a str>,
    read_default: impl FnOnce(&mut S) -> Result<bool, E>,
    mut read_override: impl FnMut(&mut S, &'a str) -> Result<Option<bool>, E>,
) -> Result<Option<&'a str>, E> {
    let mut denoms = denoms.into_iter().peekable();
    if denoms.peek().is_none() {
        return Ok(None);
    }
    let default = read_default(state)?;
    for denom in denoms {
        if !read_override(state, denom)?.unwrap_or(default) {
            return Ok(Some(denom));
        }
    }
    Ok(None)
}
