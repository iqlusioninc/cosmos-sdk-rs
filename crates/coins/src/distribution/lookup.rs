//! Public `WithdrawDelegationRewards` checks before calculating a reward.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Failures returned by the public withdrawal keeper for missing records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WithdrawalError {
    /// Staking found no validator.
    NoValidator,
    /// Staking found no delegation for this pair.
    NoDelegation,
    /// Legacy staking returned a nil validator.
    NoValidatorDistInfo,
    /// Distribution has neither a delegation nor payable accrued rewards.
    EmptyDelegationDistInfo,
}

impl WithdrawalError {
    /// Cosmos SDK error namespace.
    #[must_use]
    pub const fn codespace(self) -> &'static str {
        match self {
            Self::NoValidator | Self::NoDelegation => "staking",
            Self::NoValidatorDistInfo | Self::EmptyDelegationDistInfo => "distribution",
        }
    }

    /// ABCI error number within this codespace.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::NoValidator => 3,
            Self::NoDelegation => 19,
            Self::NoValidatorDistInfo => 6,
            Self::EmptyDelegationDistInfo => 5,
        }
    }
}

/// Next action after looking up the delegation for an explicit withdrawal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WithdrawalSource<V, D> {
    /// Settle the active delegation and initialize its next period.
    Active {
        /// Validator loaded first by the staking keeper.
        validator: V,
        /// Delegation for the requested account and validator.
        delegation: D,
    },
    /// Read the removed delegation's user outstanding rewards. An absent
    /// record here is [`WithdrawalError::EmptyDelegationDistInfo`].
    Accrued,
    /// Reject the message before calculating any rewards.
    Rejected(WithdrawalError),
}

/// Resolve a validator lookup and lazily read its delegation. Only pass
/// `None` for a known missing record. A failed read or invalid proof must
/// remain an error, including when the SDK supports deferred payments.
///
/// # Errors
/// Propagates a failed delegation lookup unchanged.
pub fn withdrawal_source<V, D, E>(
    sdk: SdkVersion,
    validator: Option<V>,
    delegation: impl FnOnce() -> Result<Option<D>, E>,
) -> Result<WithdrawalSource<V, D>, E> {
    use WithdrawalSource::{Accrued, Active, Rejected};
    let Some(validator) = validator else {
        return Ok(Rejected(
            if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
                WithdrawalError::NoValidatorDistInfo
            } else {
                WithdrawalError::NoValidator
            },
        ));
    };
    if let Some(delegation) = delegation()? {
        return Ok(Active {
            validator,
            delegation,
        });
    }
    Ok(match sdk {
        SdkVersion::Celestia(CelestiaSdk::V0_46) => {
            Rejected(WithdrawalError::EmptyDelegationDistInfo)
        }
        SdkVersion::Celestia(CelestiaSdk::V0_50Celestia1_29 | CelestiaSdk::V0_50Celestia1_31)
        | SdkVersion::OsmosisV0_50_14V30
        | SdkVersion::UpstreamV0_53_9 => Rejected(WithdrawalError::NoDelegation),
        SdkVersion::Celestia(_) => Accrued,
    })
}
