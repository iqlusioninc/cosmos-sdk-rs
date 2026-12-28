//! Unbonding delegation changes made by the staking message server.

use cosmos_sdk_math::{Int, MathError};

/// Borrowed fields of a stored unbonding entry. The SDK keeps entries in
/// insertion order. Slashing can reduce the balance below the initial amount.
#[derive(Clone, Copy, Debug)]
pub struct UnbondingEntry<'a> {
    /// Block that created the entry.
    pub creation_height: i64,
    /// Completion time in nanoseconds since the Unix epoch.
    pub completion_ns: i128,
    /// Amount originally unbonded, less any cancellations.
    pub initial_balance: &'a Int,
    /// Amount remaining after slashes and cancellations.
    pub balance: &'a Int,
}

/// Apply this change only after delegating the requested tokens back to
/// the validator. A cancellation leaves the queue and operation IDs alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cancellation {
    /// Remove the entry and delete the delegation if no entries remain.
    Remove {
        /// Index in the original SDK record.
        index: usize,
    },
    /// Write both amounts to the same entry, preserving its other fields.
    Reduce {
        /// Index in the original SDK record.
        index: usize,
        /// New amount against which to assess slashes.
        initial_balance: Int,
        /// Amount still awaiting completion.
        balance: Int,
    },
}

/// Failures distinguished by the SDK message server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CancellationError {
    /// Amount is zero or negative.
    Amount,
    /// Creation height is zero or negative.
    Height,
    /// No entry at the requested creation height.
    Missing(i64),
    /// The first matching entry has too little left.
    Insufficient,
    /// Its completion time has passed.
    Completed,
    /// Checked SDK arithmetic failed.
    Arithmetic(MathError),
}

impl std::fmt::Display for CancellationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Amount => f.write_str("invalid amount"),
            Self::Height => f.write_str("invalid height"),
            Self::Missing(height) => write!(
                f,
                "unbonding delegation entry is not found at block height {height}"
            ),
            Self::Insufficient => {
                f.write_str("amount is greater than the unbonding delegation entry balance")
            }
            Self::Completed => f.write_str("unbonding delegation is already processed"),
            Self::Arithmetic(error) => f.write_str(&error.panic_message()),
        }
    }
}

impl std::error::Error for CancellationError {}

/// Check a positive cancellation request against a single delegation in
/// stored order. The first entry with the requested height decides the
/// result, even if a later entry would cover the request. Completion at
/// the current block time is allowed until the end-block queue runs.
///
/// The caller checks the denomination and validator and supplies the block
/// time in nanoseconds since the Unix epoch.
///
/// # Errors
/// Rejects nonpositive input, a missing height, an insufficient balance or
/// a deadline in the past, in that order. Propagates arithmetic failures
/// when reducing the balances.
pub fn cancel_unbonding<'a>(
    entries: impl IntoIterator<Item = UnbondingEntry<'a>>,
    creation_height: i64,
    amount: &Int,
    now_ns: i128,
) -> Result<Cancellation, CancellationError> {
    if !amount.is_positive() {
        return Err(CancellationError::Amount);
    }
    if creation_height <= 0 {
        return Err(CancellationError::Height);
    }
    let (index, entry) = entries
        .into_iter()
        .enumerate()
        .find(|(_, e)| e.creation_height == creation_height)
        .ok_or(CancellationError::Missing(creation_height))?;
    if entry.balance < amount {
        return Err(CancellationError::Insufficient);
    }
    if entry.completion_ns < now_ns {
        return Err(CancellationError::Completed);
    }
    if entry.balance == amount {
        return Ok(Cancellation::Remove { index });
    }
    let balance = entry
        .balance
        .checked_sub(amount)
        .map_err(CancellationError::Arithmetic)?;
    let initial_balance = entry
        .initial_balance
        .checked_sub(amount)
        .map_err(CancellationError::Arithmetic)?;
    Ok(Cancellation::Reduce {
        index,
        initial_balance,
        balance,
    })
}
