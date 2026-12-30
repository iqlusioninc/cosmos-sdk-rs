//! Addition of SDK integer coins stored in denomination order.

use cosmos_sdk_math::{Int, MathError};
use std::fmt;

/// Failure of the SDK's Coins.Add operation.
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
    let sorted = |coins: &[C]| {
        coins
            .windows(2)
            .all(|pair| parts(&pair[0]).0 <= parts(&pair[1]).0)
    };
    if !sorted(left) {
        return Err(AddError::ReceiverOrder);
    }
    if !sorted(right) {
        return Err(AddError::ArgumentOrder);
    }

    let mut output = Vec::new();
    let mut a = left.iter().map(&parts).peekable();
    let mut b = right.iter().map(&parts).peekable();
    // Consume at least one coin per iteration, even when a sum cancels.
    loop {
        let denom = match (a.peek().copied(), b.peek().copied()) {
            (Some((x, _)), Some((y, _))) => x.min(y),
            (Some((x, _)), None) | (None, Some((x, _))) => x,
            (None, None) => return Ok(output),
        };
        let mut sum = Int::zero();
        for entries in [&mut a, &mut b] {
            while let Some((_, amount)) = entries.next_if(|(d, _)| *d == denom) {
                sum = sum.checked_add(amount).map_err(AddError::Arithmetic)?;
            }
        }
        if !sum.is_zero() {
            output.push(make(denom.to_owned(), sum));
        }
    }
}
