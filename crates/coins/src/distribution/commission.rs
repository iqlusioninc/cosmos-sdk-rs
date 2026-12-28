//! Validator commission withdrawal shared by the SDK keepers.

use cosmos_sdk_math::{Int, Result};

use crate::DecCoin;

/// One store or bank operation during validator commission withdrawal.
#[derive(Debug, PartialEq, Eq)]
pub enum CommissionStep<'a, C> {
    /// Store the fractional remainder as the validator's accumulated commission.
    Retain(Vec<DecCoin>),
    /// Read and update outstanding rewards, subtracting only the whole coins.
    Debit(&'a C),
    /// Resolve the application's withdrawal address and pay the nonempty amount.
    Pay(&'a C),
}

/// Whole and fractional parts of a nonzero commission.
#[derive(Debug, PartialEq, Eq)]
pub struct Commission<T> {
    whole: Vec<T>,
    remainder: Vec<DecCoin>,
}

/// Split accumulated commission using the keeper's decimal truncation.
/// An all-zero record returns `None` for the SDK's no-commission error.
/// A nonzero record below one unit still causes two store writes.
///
/// # Errors
/// Returns the first arithmetic error during truncation.
pub fn validator_commission<T>(
    earned: &[DecCoin],
    make_coin: impl FnMut(&str, Int) -> T,
) -> Result<Option<Commission<T>>> {
    if earned.iter().all(DecCoin::is_zero) {
        return Ok(None);
    }
    let (whole, remainder) = crate::truncate(earned, make_coin)?;
    Ok(Some(Commission { whole, remainder }))
}

impl<T> Commission<T> {
    /// Wrap the whole coins in the application's collection type, then apply
    /// the two accounting writes before resolving a destination. The same
    /// collection is borrowed for both the debit and the optional bank send.
    ///
    /// # Errors
    /// Returns the first keeper error. The application owns rollback.
    pub fn settle<C, E>(
        self,
        wrap: impl FnOnce(Vec<T>) -> C,
        mut apply: impl FnMut(CommissionStep<'_, C>) -> std::result::Result<(), E>,
    ) -> std::result::Result<C, E> {
        let pay = !self.whole.is_empty();
        let amount = wrap(self.whole);
        apply(CommissionStep::Retain(self.remainder))?;
        apply(CommissionStep::Debit(&amount))?;
        if pay {
            apply(CommissionStep::Pay(&amount))?;
        }
        Ok(amount)
    }
}
