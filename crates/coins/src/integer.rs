//! Addition and subtraction of SDK integer coins stored in denomination order.

use cosmos_sdk_math::{Int, MathError};
use std::fmt;

/// Failure adding or subtracting SDK coins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddError {
    /// The receiver has a descending pair.
    ReceiverOrder,
    /// The argument has a descending pair.
    ArgumentOrder,
    /// An intermediate sum exceeds the SDK integer range.
    Arithmetic(MathError),
}

impl fmt::Display for AddError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReceiverOrder => f.write_str("Coins (self) must be sorted"),
            Self::ArgumentOrder => f.write_str("Wrong argument: coins must be sorted"),
            Self::Arithmetic(error) => f.write_str(&error.panic_message()),
        }
    }
}

impl std::error::Error for AddError {}

/// Add two sorted slices in linear time, borrowing their original coin types.
/// The SDK permits equal denominations here. It adds entries from the
/// receiver first, then the argument, and excludes zero sums from the result.
/// The caller supplies a stable denomination and amount accessor.
///
/// # Errors
/// Check both orderings before arithmetic. Report an intermediate overflow
/// even when a subsequent entry would bring the sum back into range.
pub fn add<C>(
    left: &[C],
    right: &[C],
    parts: impl Fn(&C) -> (&str, &Int),
    mut make: impl FnMut(String, Int) -> C,
) -> Result<Vec<C>, AddError> {
    merge(
        left.iter().map(&parts),
        right.iter().map(&parts),
        Int::checked_add,
        |d, n| make(d.to_owned(), n),
    )
}

/// Compute `Coins.SafeSub` on a stored balance and an already normalized
/// payment. The caller handles `NewCoins` sorting and validation of the
/// payment. The result includes negative amounts and omits zeroes.
/// The output constructor can borrow the original denominations.
///
/// # Errors
/// Check both input orders before arithmetic. Sum every balance for a
/// denomination before subtracting any payment for that denomination.
pub fn subtract<'a, C>(
    balance: impl Iterator<Item = (&'a str, &'a Int)> + Clone,
    payment: impl Iterator<Item = (&'a str, &'a Int)> + Clone,
    make: impl FnMut(&'a str, Int) -> C,
) -> Result<Vec<C>, AddError> {
    merge(balance, payment, Int::checked_sub, make)
}

fn merge<'a, C>(
    left: impl Iterator<Item = (&'a str, &'a Int)> + Clone,
    right: impl Iterator<Item = (&'a str, &'a Int)> + Clone,
    combine: fn(&Int, &Int) -> Result<Int, MathError>,
    mut make: impl FnMut(&'a str, Int) -> C,
) -> Result<Vec<C>, AddError> {
    if !left.clone().map(|(d, _)| d).is_sorted() {
        return Err(AddError::ReceiverOrder);
    }
    if !right.clone().map(|(d, _)| d).is_sorted() {
        return Err(AddError::ArgumentOrder);
    }
    let mut output = Vec::new();
    let mut a = left.peekable();
    let mut b = right.peekable();
    // Consume at least one coin per iteration, even when a sum cancels.
    loop {
        let denom = match (a.peek().copied(), b.peek().copied()) {
            (Some((x, _)), Some((y, _))) => x.min(y),
            (Some((x, _)), None) | (None, Some((x, _))) => x,
            (None, None) => return Ok(output),
        };
        let mut sum = Int::zero();
        while let Some((_, amount)) = a.next_if(|(d, _)| *d == denom) {
            sum = sum.checked_add(amount).map_err(AddError::Arithmetic)?;
        }
        while let Some((_, amount)) = b.next_if(|(d, _)| *d == denom) {
            sum = combine(&sum, amount).map_err(AddError::Arithmetic)?;
        }
        if !sum.is_zero() {
            output.push(make(denom, sum));
        }
    }
}
