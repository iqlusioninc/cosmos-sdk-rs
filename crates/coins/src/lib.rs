//! Bank balance decoding and decimal arithmetic for Cosmos SDK keepers.
//!
//! Denomination validation, transaction decoding and ABCI errors stay with
//! the application. Operations take borrowed slices so an existing keeper
//! can use its own collection type without copying the input.

pub mod bank;
pub mod distribution;
pub mod escrow;
pub mod feegrant;
pub mod governance;
pub mod integer;
pub mod staking;
pub mod vesting;

use std::collections::BTreeMap;
use std::fmt;

use cosmos_sdk_math::{Int, LegacyDec, Result};

/// Gas charged for each bank or staking authorization list entry visited.
pub const LIST_GAS_PER_ITERATION: u64 = 10;

/// Incremental SDK coin addition for callers receiving individual coins.
/// This preserves input-order overflow checks without merging a growing
/// sorted vector after each coin. The caller validates denominations and
/// individual amounts before adding them.
#[derive(Debug, Default)]
pub struct CoinTotals(BTreeMap<String, Int>);

impl CoinTotals {
    /// Add one amount. A zero total removes the denomination.
    ///
    /// # Errors
    /// A sum outside the SDK integer range leaves the old total unchanged.
    pub fn add(&mut self, denom: String, amount: Int) -> Result<()> {
        use std::collections::btree_map::Entry;

        if amount.is_zero() {
            return Ok(());
        }
        match self.0.entry(denom) {
            Entry::Vacant(entry) => {
                entry.insert(amount);
            }
            Entry::Occupied(mut entry) => {
                let sum = entry.get().checked_add(&amount)?;
                if sum.is_zero() {
                    entry.remove();
                } else {
                    entry.insert(sum);
                }
            }
        }
        Ok(())
    }
}

impl IntoIterator for CoinTotals {
    type Item = (String, Int);
    type IntoIter = std::collections::btree_map::IntoIter<String, Int>;

    /// Emit distinct nonzero totals in SDK denomination order.
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// A denomination and its 18-place fixed-point amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecCoin {
    /// Denomination as stored by the application.
    pub denom: String,
    /// Amount, possibly signed during arithmetic.
    pub amount: LegacyDec,
}

impl DecCoin {
    /// Build a coin without applying a chain's denomination policy.
    pub fn new(denom: impl Into<String>, amount: LegacyDec) -> Self {
        Self {
            denom: denom.into(),
            amount,
        }
    }

    /// Whether the amount is zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.amount.is_zero()
    }
}

impl fmt::Display for DecCoin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.amount, self.denom)
    }
}

/// Merge two denomination-ordered sets and drop zero amounts.
///
/// # Errors
/// Returns the first overflow in merge order.
pub fn add(left: &[DecCoin], right: &[DecCoin]) -> Result<Vec<DecCoin>> {
    let mut out = Vec::with_capacity(left.len().max(right.len()));
    let (mut a, mut b) = (left, right);
    while let (Some((x, xs)), Some((y, ys))) = (a.split_first(), b.split_first()) {
        let coin = match x.denom.cmp(&y.denom) {
            std::cmp::Ordering::Less => {
                a = xs;
                x.clone()
            }
            std::cmp::Ordering::Greater => {
                b = ys;
                y.clone()
            }
            std::cmp::Ordering::Equal => {
                a = xs;
                b = ys;
                DecCoin::new(&x.denom, x.amount.checked_add(&y.amount)?)
            }
        };
        if !coin.is_zero() {
            out.push(coin);
        }
    }
    out.extend(a.iter().chain(b).filter(|coin| !coin.is_zero()).cloned());
    Ok(out)
}

/// Subtract two denomination-ordered sets and report any negative balance.
///
/// # Errors
/// Returns the first overflow in merge order.
pub fn safe_sub(left: &[DecCoin], right: &[DecCoin]) -> Result<(Vec<DecCoin>, bool)> {
    let negative: Vec<_> = right
        .iter()
        .map(|coin| DecCoin::new(&coin.denom, coin.amount.neg()))
        .collect();
    let diff = add(left, &negative)?;
    let has_negative = diff.iter().any(|coin| coin.amount.is_negative());
    Ok((diff, has_negative))
}

// Go adds each nonzero result to a sorted accumulator. Apply the operation
// before combining duplicates. Changing this order changes rounding and
// can hide an intermediate overflow.
fn map_amounts(
    coins: &[DecCoin],
    apply: impl Fn(&LegacyDec) -> Result<LegacyDec>,
) -> Result<Vec<DecCoin>> {
    if coins.is_sorted_by(|a, b| a.denom < b.denom) {
        let mut out = Vec::with_capacity(coins.len());
        for coin in coins {
            let amount = apply(&coin.amount)?;
            if !amount.is_zero() {
                out.push(DecCoin::new(&coin.denom, amount));
            }
        }
        return Ok(out);
    }

    let mut sums: BTreeMap<&str, LegacyDec> = BTreeMap::new();
    for coin in coins {
        let amount = apply(&coin.amount)?;
        if !amount.is_zero() {
            let entry = sums.entry(&coin.denom).or_default();
            *entry = entry.checked_add(&amount)?;
        }
    }
    Ok(sums
        .into_iter()
        .filter(|(_, amount)| !amount.is_zero())
        .map(|(denom, amount)| DecCoin::new(denom, amount))
        .collect())
}

/// Multiply each amount with ties rounded to the nearest even atom.
///
/// # Errors
/// Returns the first overflowing product or sum.
pub fn mul(coins: &[DecCoin], factor: &LegacyDec) -> Result<Vec<DecCoin>> {
    map_amounts(coins, |x| x.checked_mul(factor))
}

/// Multiply each amount and truncate toward zero.
///
/// # Errors
/// Returns the first overflowing product or sum.
pub fn mul_truncate(coins: &[DecCoin], factor: &LegacyDec) -> Result<Vec<DecCoin>> {
    if factor.is_zero() {
        return Ok(Vec::new());
    }
    map_amounts(coins, |x| x.checked_mul_truncate(factor))
}

/// Divide each amount and truncate toward zero.
///
/// # Errors
/// Returns a division-by-zero error even on empty input, or the first
/// overflowing quotient or sum.
pub fn quo_truncate(coins: &[DecCoin], divisor: &LegacyDec) -> Result<Vec<DecCoin>> {
    if divisor.is_zero() {
        return Err(cosmos_sdk_math::MathError::DivideByZero);
    }
    map_amounts(coins, |x| x.checked_quo_truncate(divisor))
}

/// Take the smaller amount for each denomination in the left set.
/// Preserve left order and use the first right match, with zero for a
/// missing denomination. Remove zero results.
#[must_use]
pub fn intersect(left: &[DecCoin], right: &[DecCoin]) -> Vec<DecCoin> {
    let ordered = |a: &DecCoin, b: &DecCoin| a.denom <= b.denom;
    let sorted = left.is_sorted_by(ordered) && right.is_sorted_by(ordered);
    let mut first = BTreeMap::new();
    if !sorted {
        for coin in right {
            first.entry(&coin.denom).or_insert(&coin.amount);
        }
    }
    let mut rest = right;
    let mut result = Vec::new();
    let zero = LegacyDec::zero();
    for coin in left {
        let amount = if sorted {
            // Keep a match available for the next left coin of the same name.
            while let Some((head, tail)) = rest.split_first() {
                if head.denom >= coin.denom {
                    break;
                }
                rest = tail;
            }
            rest.first()
                .filter(|c| c.denom == coin.denom)
                .map(|c| &c.amount)
        } else {
            first.get(&coin.denom).copied()
        };
        let minimum = LegacyDec::min_dec(&coin.amount, amount.unwrap_or(&zero));
        if !minimum.is_zero() {
            result.push(DecCoin::new(&coin.denom, minimum));
        }
    }
    result
}

/// Split each amount into integer coins and decimal change. Construct
/// integer coins with the caller's type. The Go SDK adds each component
/// separately, so fractional parts of duplicates can sum to a whole token
/// without carrying into the integer result.
///
/// # Errors
/// Returns the first overflow in input order.
pub fn truncate<T>(
    coins: &[DecCoin],
    mut make_coin: impl FnMut(&str, Int) -> T,
) -> Result<(Vec<T>, Vec<DecCoin>)> {
    let mut truncated = Vec::new();
    let mut change = Vec::new();
    let mut append = |denom: &str, whole: Int, fraction: LegacyDec| {
        if !whole.is_zero() {
            truncated.push(make_coin(denom, whole));
        }
        if !fraction.is_zero() {
            change.push(DecCoin::new(denom, fraction));
        }
    };

    let unique_ordered = coins.is_sorted_by(|a, b| a.denom < b.denom);
    let mut sums: BTreeMap<&str, (Int, LegacyDec)> = BTreeMap::new();
    for coin in coins {
        let whole = coin.amount.truncate_int();
        let fraction = coin.amount.checked_sub(&LegacyDec::from_int(&whole))?;
        if unique_ordered {
            append(&coin.denom, whole, fraction);
        } else {
            let (units, remainder) = sums.entry(&coin.denom).or_default();
            *units = units.checked_add(&whole)?;
            *remainder = remainder.checked_add(&fraction)?;
        }
    }
    for (denom, (whole, fraction)) in sums {
        append(denom, whole, fraction);
    }
    Ok((truncated, change))
}
