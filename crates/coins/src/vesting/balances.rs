//! Multi-denomination getters shared by the standard vesting accounts.
use super::{Delegated, Release, Schedule};
use crate::CoinTotals;
use cosmos_sdk_math::{Int, MathError};
use std::{convert::Infallible, fmt};

/// A decoded SDK coin list, in denomination order. The continuous
/// account's vested list can include zeros after rounding.
pub type Amounts = Vec<(String, Int)>;

/// The first failure in a standard vesting getter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BalanceError<E = Infallible> {
    /// The host could not decode a completed payment.
    Period(E),
    /// A payment's denominations were out of order.
    PeriodOrder,
    /// The original grant was out of order.
    OriginalOrder,
    /// More coins have vested than were granted.
    Negative,
    /// SDK fixed-point or integer arithmetic failed.
    Arithmetic(MathError),
}

impl<E> From<MathError> for BalanceError<E> {
    fn from(error: MathError) -> Self {
        Self::Arithmetic(error)
    }
}

impl<E: fmt::Display> fmt::Display for BalanceError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Period(error) => error.fmt(f),
            Self::PeriodOrder => f.write_str("Wrong argument: coins must be sorted"),
            Self::OriginalOrder => f.write_str("Coins (self) must be sorted"),
            Self::Negative => f.write_str("negative coin amount"),
            Self::Arithmetic(error) => f.write_str(&error.panic_message()),
        }
    }
}

impl<E: std::error::Error> std::error::Error for BalanceError<E> {}

fn sorted(coins: &[(String, Int)]) -> bool {
    coins.windows(2).all(|pair| pair[0].0 <= pair[1].0)
}

impl Schedule {
    /// Compute the vested amount for each denomination. Decode payments
    /// only in the completed prefix. The SDK uses the original grant at
    /// the end of the schedule, without reading any payment.
    ///
    /// # Errors
    /// Returns the first payment, ordering or arithmetic error.
    pub fn vested<P, E>(
        self,
        now: i64,
        original: &[(String, Int)],
        periods: &[P],
        length: impl Fn(&P) -> i64,
        mut decode: impl FnMut(&P) -> Result<Amounts, E>,
    ) -> Result<Amounts, BalanceError<E>> {
        match self.release(now, periods.iter().map(length))? {
            Release::None => Ok(Vec::new()),
            Release::Full => Ok(original.to_vec()),
            Release::Fraction(scalar) => original
                .iter()
                .map(|(denom, n)| Ok((denom.clone(), scalar.apply(n)?)))
                .collect(),
            Release::Periods(count) => {
                let mut sum = CoinTotals::default();
                for period in &periods[..count] {
                    let payment = decode(period).map_err(BalanceError::Period)?;
                    if !sorted(&payment) {
                        return Err(BalanceError::PeriodOrder);
                    }
                    for (denom, n) in payment {
                        sum.add(denom, n)?;
                    }
                }
                Ok(sum.into_iter().collect())
            }
        }
    }
}

/// Subtract the vested payment from the original grant. Ignore zeros
/// introduced by fractional releases and omit depleted denominations.
///
/// # Errors
/// Returns the SDK error for an invalid original or an excessive payment.
pub fn unvested(original: &[(String, Int)], vested: Amounts) -> Result<Amounts, BalanceError> {
    use crate::integer::{self, AddError};

    // SDK SafeSub normalizes the second operand. Scheduled payments are
    // already ordered, so the normal path only needs a linear merge.
    let mut payment = vested;
    if !sorted(&payment) {
        payment.sort_by(|a, b| a.0.cmp(&b.0));
    }
    for (_, amount) in &mut payment {
        *amount = amount.neg();
    }
    let coins = integer::add(original, &payment, |c| (&c.0, &c.1), |d, n| (d, n)).map_err(
        |err| match err {
            AddError::ReceiverOrder => BalanceError::OriginalOrder,
            AddError::ArgumentOrder => BalanceError::PeriodOrder,
            AddError::Arithmetic(error) => BalanceError::Arithmetic(error),
        },
    )?;
    if coins.iter().any(|(_, amount)| amount.is_negative()) {
        return Err(BalanceError::Negative);
    }
    Ok(coins)
}

/// Deduct delegated vesting from each unvested amount, down to zero.
/// Both lists are in SDK denomination order. A delegated denomination
/// absent from the remaining grant does not lock any bank balance.
///
/// # Errors
/// Returns an arithmetic error on inconsistent signed balances.
pub fn locked(
    mut remaining: Amounts,
    delegated: &[(String, Int)],
) -> Result<Amounts, BalanceError> {
    let mut next = delegated.iter().peekable();
    for (denom, n) in &mut remaining {
        while next
            .next_if(|(name, _)| name.as_str() < denom.as_str())
            .is_some()
        {}
        if let Some((_, vesting)) = next.next_if(|(name, _)| name == denom) {
            *n = Delegated {
                vesting: vesting.clone(),
                free: Int::zero(),
            }
            .locked(n)?;
        }
    }
    remaining.retain(|(_, n)| !n.is_zero());
    Ok(remaining)
}
