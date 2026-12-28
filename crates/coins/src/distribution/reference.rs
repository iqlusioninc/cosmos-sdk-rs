//! Historical reward references held by a validator, delegation, or slash.

use core::{fmt, num::NonZeroU32};

use cosmos_sdk_version::SdkVersion;

/// The Go distribution keeper panics at these two checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceError {
    /// The increment would fail this release's upper-bound check.
    TooMany,
    /// No reference remains to release.
    Underflow,
}

impl fmt::Display for ReferenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooMany => "reference count should never exceed 2",
            Self::Underflow => "cannot set negative reference count",
        })
    }
}

impl std::error::Error for ReferenceError {}

/// Acquire a reference to an existing reward record. SDK v0.53.9 checks
/// the incremented uint32, including wraparound. The other releases check
/// the old count, so they accept the transition from two to three.
///
/// # Errors
/// Returns the keeper panic if the count being checked exceeds two.
pub const fn acquire_reference(sdk: SdkVersion, count: u32) -> Result<u32, ReferenceError> {
    let next = count.wrapping_add(1);
    let checked = match sdk {
        SdkVersion::UpstreamV0_53_9 => next,
        _ => count,
    };
    if checked > 2 {
        return Err(ReferenceError::TooMany);
    }
    Ok(next)
}

/// Release one reference. Delete the historical key when this returns
/// `None`. A retained key stores the returned positive count.
///
/// # Errors
/// Returns the keeper panic when the current count is zero.
pub fn release_reference(count: u32) -> Result<Option<NonZeroU32>, ReferenceError> {
    let next = count.checked_sub(1).ok_or(ReferenceError::Underflow)?;
    Ok(NonZeroU32::new(next))
}
