//! Bank operations selected by the staking keeper's Delegate method.
//! The caller handles balances, vesting, chain hooks and gas.

/// Module account holding stake for bonded validators.
pub const BONDED_POOL: &str = "bonded_tokens_pool";
/// Module account holding stake outside the bonded set.
pub const NOT_BONDED_POOL: &str = "not_bonded_tokens_pool";

/// Protobuf bond status from cosmos.staking.v1beta1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BondStatus {
    /// Unknown or absent status.
    Unspecified = 0,
    /// Outside the validator set.
    Unbonded = 1,
    /// Leaving the set with a pending completion.
    Unbonding = 2,
    /// Active in the validator set.
    Bonded = 3,
}

impl BondStatus {
    /// Whether `Unbond` calls `RemoveValidator` after writing the updated
    /// token and share balances. Pass the validator's remaining shares,
    /// including all delegators. An unbonding record stays until maturity.
    #[must_use]
    pub fn remove_after_unbond(self, remaining: &cosmos_sdk_math::LegacyDec) -> bool {
        self == Self::Unbonded && remaining.is_zero()
    }

    /// Module account holding a validator's tokens. Unknown statuses
    /// require a keeper error, even when a caller expects no balance.
    #[must_use]
    pub const fn pool(self) -> Option<&'static str> {
        match self {
            Self::Bonded => Some(BONDED_POOL),
            Self::Unbonding | Self::Unbonded => Some(NOT_BONDED_POOL),
            Self::Unspecified => None,
        }
    }

    /// Decode a stored status, mapping unknown integers to the default.
    #[must_use]
    pub const fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::Unbonded,
            2 => Self::Unbonding,
            3 => Self::Bonded,
            _ => Self::Unspecified,
        }
    }

    /// Protobuf enum name used in SDK JSON.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unspecified => "BOND_STATUS_UNSPECIFIED",
            Self::Unbonded => "BOND_STATUS_UNBONDED",
            Self::Unbonding => "BOND_STATUS_UNBONDING",
            Self::Bonded => "BOND_STATUS_BONDED",
        }
    }
}

/// A single bank operation, before the keeper issues new shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegationTransfer {
    /// Delegate from the account into the specified module, tracking vesting.
    FromAccount(&'static str),
    /// Move stake from the not-bonded pool to the bonded pool.
    Bond,
    /// Move stake from the bonded pool to the not-bonded pool.
    Unbond,
    /// Both validators use the same pool. Skip the bank call entirely.
    Stay,
}

/// Invalid keeper arguments. The Go SDK panics on each of these cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelegationError {
    /// Bonded tokens cannot be debited from an account.
    BondedAccount,
    /// The account transfer has no valid recipient pool.
    InvalidValidator,
    /// No pool corresponds to the incoming stake.
    UnknownSource,
}

impl DelegationError {
    /// The Go keeper's panic text, for the application's recovery boundary.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::BondedAccount => "delegation token source cannot be bonded",
            Self::InvalidValidator => "invalid validator status",
            Self::UnknownSource => "unknown token source bond status",
        }
    }
}

/// Decide how the staking keeper funds a delegation. Account deposits
/// validate the destination explicitly. Pool transfers only test whether
/// the destination is bonded, including when the status is unspecified.
///
/// # Errors
///
/// Returns the first invalid argument in the keeper's evaluation order.
pub const fn delegation_transfer(
    source: BondStatus,
    destination: BondStatus,
    subtract_account: bool,
) -> Result<DelegationTransfer, DelegationError> {
    use BondStatus::{Bonded, Unbonded, Unbonding, Unspecified};
    use DelegationTransfer::{Bond, FromAccount, Stay, Unbond};

    if subtract_account {
        if matches!(source, Bonded) {
            return Err(DelegationError::BondedAccount);
        }
        return match destination.pool() {
            Some(pool) => Ok(FromAccount(pool)),
            None => Err(DelegationError::InvalidValidator),
        };
    }

    match (source, destination) {
        (Unspecified, _) => Err(DelegationError::UnknownSource),
        (Bonded, Bonded) | (Unbonded | Unbonding, Unspecified | Unbonded | Unbonding) => Ok(Stay),
        (Bonded, _) => Ok(Unbond),
        (Unbonded | Unbonding, Bonded) => Ok(Bond),
    }
}
