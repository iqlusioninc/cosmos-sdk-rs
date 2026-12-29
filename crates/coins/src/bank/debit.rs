//! Single-denomination step in the bank keeper's `subUnlockedCoins`.
use core::fmt;
use cosmos_sdk_math::{Int, MathError};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// A failed debit never yields a new balance. The caller applies its
/// normal transaction error or panic recovery policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebitError {
    /// Single-coin queries and v0.46 debits panic on a negative difference.
    NegativeCoin,
    /// The message that wraps the SDK insufficient funds error.
    InsufficientFunds(String),
    /// A difference exceeded the SDK integer range.
    Arithmetic(MathError),
}

impl fmt::Display for DebitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeCoin => f.write_str("negative coin amount"),
            Self::InsufficientFunds(reason) => f.write_str(reason),
            Self::Arithmetic(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for DebitError {}

/// Spendable amount for a single denomination. The caller reads the
/// balance first and then the vesting lock, in bank query order.
///
/// # Errors
///
/// Returns the `Coin.SubAmount` panic for a negative result or a
/// difference outside the SDK integer range.
pub fn spendable_coin(balance: &Int, locked: &Int) -> Result<Int, DebitError> {
    let amount = balance
        .checked_sub(locked)
        .map_err(DebitError::Arithmetic)?;
    if amount.is_negative() {
        return Err(DebitError::NegativeCoin);
    }
    Ok(amount)
}

/// Check spendable funds and return the new total balance, including
/// locked coins. Call once per requested denomination after validating
/// the send, in the keeper's iteration order. All amounts are nonnegative
/// and in the same denomination.
///
/// # Errors
///
/// Returns the release's failure when locked funds exceed the balance or
/// the requested amount exceeds the unlocked balance.
pub fn debit_unlocked(
    version: SdkVersion,
    denom: &str,
    balance: &Int,
    locked: &Int,
    amount: &Int,
) -> Result<Int, DebitError> {
    let legacy = version == SdkVersion::Celestia(CelestiaSdk::V0_46);
    let spendable = match spendable_coin(balance, locked) {
        // Modern sends use Coins.SafeSub and return a bank error on
        // the same input that raises a panic in a single-coin query.
        Err(DebitError::NegativeCoin) if !legacy => {
            return Err(DebitError::InsufficientFunds(format!(
                "locked amount exceeds account balance funds: {locked}{denom} > {balance}{denom}"
            )));
        }
        other => other?,
    };
    if &spendable < amount {
        let prefix = if legacy { "" } else { "spendable balance " };
        return Err(DebitError::InsufficientFunds(format!(
            "{prefix}{spendable}{denom} is smaller than {amount}{denom}"
        )));
    }
    balance.checked_sub(amount).map_err(DebitError::Arithmetic)
}
