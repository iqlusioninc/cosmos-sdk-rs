//! Bank keeper order for delegation to a module and undelegation refunds.

use cosmos_sdk_version::SdkVersion;

/// Direction of a transfer between a delegator and a staking module.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StakeTransfer {
    /// Delegate from the account's full balance, including locked coins.
    Delegate,
    /// Return unlocked coins from the module to the delegator.
    Refund,
}

/// A keeper operation for [`transfer_stake`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StakeStep {
    /// Require the module account in either direction.
    ModuleAccount,
    /// Apply the Osmosis restriction on delegating from a clawback account.
    CheckClawback,
    /// Reject invalid coin sets before hooks or balance changes.
    Validate,
    /// Run the Osmosis blocking hook for the destination.
    BlockBeforeSend,
    /// Run the Osmosis tracking hook for the destination.
    TrackBeforeSend,
    /// Debit the source. For a delegation, retain its prior balances.
    Debit,
    /// Look up the delegator and update delegated vesting and free coins.
    TrackVesting,
    /// Emit the coin spent event for the source.
    Spent,
    /// Add to the destination balance and emit the coin received event.
    Credit,
}

/// Apply the SDK bank keeper's `DelegateCoins` or `UndelegateCoins`.
///
/// # Errors
/// Return the first keeper error without running later steps. The caller owns transaction rollback. In
/// particular, a refund emits its spent event before looking up the
/// delegator, even when that lookup fails.
pub fn transfer_stake<E>(
    sdk: SdkVersion,
    direction: StakeTransfer,
    mut apply: impl FnMut(StakeStep) -> Result<(), E>,
) -> Result<(), E> {
    use StakeStep::{
        BlockBeforeSend, CheckClawback, Credit, Debit, ModuleAccount, Spent, TrackBeforeSend,
        TrackVesting, Validate,
    };

    apply(ModuleAccount)?;
    let osmosis = sdk == SdkVersion::OsmosisV0_50_14V30;
    if osmosis && direction == StakeTransfer::Delegate {
        apply(CheckClawback)?;
    }
    apply(Validate)?;
    if osmosis {
        apply(BlockBeforeSend)?;
        apply(TrackBeforeSend)?;
    }
    apply(Debit)?;
    match direction {
        StakeTransfer::Delegate => {
            apply(TrackVesting)?;
            apply(Spent)?;
        }
        StakeTransfer::Refund => {
            apply(Spent)?;
            apply(TrackVesting)?;
        }
    }
    apply(Credit)
}
