//! Staking and signing checks made by the slashing keeper's Unjail method.
//! Keep the two phases separate. The keeper only looks up the signing
//! record once the operator has enough stake and is actually jailed.

use core::fmt;
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// First failed unjail requirement. Only use the missing-record variants
/// for confirmed absence. Propagate store failures separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnjailError {
    /// No validator for the supplied operator address.
    NoValidator(SdkVersion),
    /// The operator has no delegation to itself.
    NoSelfDelegation(SdkVersion),
    /// Whole tokens backing the self-delegation are below the minimum.
    BelowMinimum {
        /// Truncated token value.
        tokens: Int,
        /// Operator's minimum self-delegation.
        minimum: Int,
    },
    /// The operator is already out of jail.
    NotJailed,
    /// The signing record is tombstoned or its jail deadline is in the future.
    StillJailed,
}

impl UnjailError {
    // Legacy staking returns nil on a missing record. The slashing
    // keeper then creates its own error. Later staking keepers return
    // an error directly, so both the codespace and the code change.
    const fn detail(&self) -> (&'static str, u32, &'static str) {
        match self {
            Self::NoValidator(SdkVersion::Celestia(CelestiaSdk::V0_46)) => (
                "slashing",
                2,
                "address is not associated with any known validator",
            ),
            Self::NoValidator(_) => ("staking", 3, "validator does not exist"),
            Self::NoSelfDelegation(SdkVersion::Celestia(CelestiaSdk::V0_46)) => (
                "slashing",
                6,
                "validator has no self-delegation; cannot be unjailed",
            ),
            Self::NoSelfDelegation(_) => (
                "staking",
                19,
                "no delegation for (address, validator) tuple",
            ),
            Self::BelowMinimum { .. } => (
                "slashing",
                7,
                "validator's self delegation less than minimum; cannot be unjailed",
            ),
            Self::NotJailed => ("slashing", 5, "validator not jailed; cannot be unjailed"),
            Self::StillJailed => ("slashing", 4, "validator still jailed; cannot be unjailed"),
        }
    }

    /// ABCI namespace of the keeper that rejected the operation.
    #[must_use]
    pub const fn codespace(&self) -> &'static str {
        self.detail().0
    }

    /// ABCI code within the error's namespace.
    #[must_use]
    pub const fn code(&self) -> u32 {
        self.detail().1
    }
}

impl fmt::Display for UnjailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::BelowMinimum { tokens, minimum } = self {
            write!(f, "{tokens} less than {minimum}: ")?;
        }
        f.write_str(self.detail().2)
    }
}

impl core::error::Error for UnjailError {}

/// Check the self-delegation value returned by the validator's
/// [`tokens_from_shares`](super::ExchangeRate::tokens_from_shares).
///
/// # Errors
///
/// An insufficient stake precedes the check for an already free validator.
pub fn check_unjail_stake(
    stake: &LegacyDec,
    minimum: &Int,
    jailed: bool,
) -> Result<(), UnjailError> {
    let tokens = stake.truncate_int();
    if &tokens < minimum {
        return Err(UnjailError::BelowMinimum {
            tokens,
            minimum: minimum.clone(),
        });
    }
    if !jailed {
        return Err(UnjailError::NotJailed);
    }
    Ok(())
}

/// Check an existing signing record. A validator that never bonded may
/// have no record and skips this phase. Both times are Unix nanoseconds.
///
/// # Errors
///
/// A tombstone always prevents release. A temporary jail allows release
/// at exactly the stored deadline.
pub fn check_unjail_signing(
    tombstoned: bool,
    now_ns: i128,
    jailed_until_ns: i128,
) -> Result<(), UnjailError> {
    if tombstoned || now_ns < jailed_until_ns {
        return Err(UnjailError::StillJailed);
    }
    Ok(())
}
