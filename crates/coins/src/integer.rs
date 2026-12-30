//! Construction, validation and arithmetic for SDK integer coins.

use cosmos_sdk_math::{Int, MathError};
use cosmos_sdk_version::SdkVersion;
use std::fmt;

mod compare;
pub(crate) use compare::amount;
pub use compare::{
    denoms_subset_of, is_all_gt, is_all_gte, is_any_gt, is_any_gte, sorted_denoms_subset_of,
};

/// Validate an integer coin list as supplied, using the effective SDK.
/// No amount can be nil after decoding to `Int`.
///
/// # Errors
/// Return the first `Coins.Validate` diagnostic.
pub fn validate<C>(
    sdk: SdkVersion,
    coins: &[C],
    parts: impl Fn(&C) -> (&str, &Int),
) -> Result<(), String> {
    cosmos_sdk_types::coins::validate(
        sdk,
        coins,
        |coin| parts(coin).0,
        |coin| Ok::<_, std::convert::Infallible>(parts(coin).1.is_positive()),
    )
    .map_err(|error| {
        let Ok(message) = error.into_message(|| {
            let (denom, amount) = parts(&coins[0]);
            format!("{amount}{denom}")
        });
        message
    })
}

/// A rejected `sdk.NewCoins` argument, in the order printed by Go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidCoins {
    /// Nonzero entries after sorting by denomination.
    pub coins: String,
    /// The first validation error.
    pub reason: String,
}

impl fmt::Display for InvalidCoins {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid coin set {}: {}", self.coins, self.reason)
    }
}

impl std::error::Error for InvalidCoins {}

/// Apply `sdk.NewCoins` to decoded entries. Drop zero amounts before
/// sorting and validation. Payment normalization must precede `SafeSub`.
/// Pass a vector of references to keep the original entries in place.
///
/// # Errors
/// Reject repeated or invalid denominations and negative amounts.
pub fn new_coins<C>(
    sdk: SdkVersion,
    mut coins: Vec<C>,
    parts: impl Fn(&C) -> (&str, &Int),
) -> Result<Vec<C>, InvalidCoins> {
    coins.retain(|c| !parts(c).1.is_zero());
    if !coins.iter().map(|c| parts(c).0).is_sorted() {
        coins.sort_by(|a, b| parts(a).0.cmp(parts(b).0));
    }
    if let Err(reason) = validate(sdk, &coins, &parts) {
        let mut text = String::new();
        for coin in &coins {
            let (denom, amount) = parts(coin);
            if !text.is_empty() {
                text.push(',');
            }
            text.push_str(&amount.to_string());
            text.push_str(denom);
        }
        return Err(InvalidCoins {
            coins: text,
            reason,
        });
    }
    Ok(coins)
}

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

/// Failures from `SafeSub`, in Go evaluation order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubError {
    /// The payment is invalid after removing zeroes and sorting.
    Payment(InvalidCoins),
    /// The receiver is unsorted or a difference exceeds the SDK range.
    Difference(AddError),
}

impl fmt::Display for SubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Payment(error) => error.fmt(f),
            Self::Difference(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SubError {}

/// Subtract a raw SDK payment, returning the difference and whether
/// any denomination went negative. The receiver may repeat denominations.
/// Only the payment goes through `NewCoins`.
///
/// # Errors
/// Reject an invalid payment before checking receiver order and arithmetic.
pub fn safe_sub<C>(
    sdk: SdkVersion,
    balance: &[C],
    payment: &[C],
    parts: impl Fn(&C) -> (&str, &Int),
    mut make: impl FnMut(String, Int) -> C,
) -> Result<(Vec<C>, bool), SubError> {
    let payment =
        new_coins(sdk, payment.iter().collect(), |c| parts(*c)).map_err(SubError::Payment)?;
    let mut negative = false;
    let result = subtract(
        balance.iter().map(&parts),
        payment.into_iter().map(&parts),
        |denom, value| {
            negative |= value.is_negative();
            make(denom.to_owned(), value)
        },
    )
    .map_err(SubError::Difference)?;
    Ok((result, negative))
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
