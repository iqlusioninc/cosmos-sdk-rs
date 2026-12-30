//! SDK comparisons for raw coin lists with valid denominations.
//!
//! The SDK does not normalize the arguments. Preserve its binary search,
//! including the choice of entry in a list with repeated denominations.

use cosmos_sdk_math::Int;

pub(crate) fn amount<'a, C>(
    coins: &'a [C],
    denom: &str,
    parts: &impl Fn(&C) -> (&str, &Int),
) -> Option<&'a Int> {
    cosmos_sdk_types::coins::find(coins, denom, |c| parts(c).0).map(|c| parts(c).1)
}

/// SDK `Coins.DenomsSubsetOf`. A zero balance does not cover a denomination.
/// Callers must validate the denominations before comparison.
pub fn denoms_subset_of<C>(a: &[C], b: &[C], parts: impl Fn(&C) -> (&str, &Int)) -> bool {
    a.len() <= b.len()
        && a.iter()
            .all(|coin| amount(b, parts(coin).0, &parts).is_some_and(|n| !n.is_zero()))
}

/// SDK `Coins.IsAllGT`. The first list must be nonempty and cover
/// every denomination in the second. Both lists need valid denominations.
pub fn is_all_gt<C>(a: &[C], b: &[C], parts: impl Fn(&C) -> (&str, &Int)) -> bool {
    !a.is_empty()
        && b.len() <= a.len()
        && b.iter().all(|coin| {
            let (d, n) = parts(coin);
            amount(a, d, &parts).is_some_and(|v| !v.is_zero() && v > n)
        })
}

/// SDK `Coins.IsAllGTE`. An empty first list cannot cover a nonempty
/// second list, even if all its amounts are zero. In a nonempty first list
/// missing amounts count as zero. Both lists need valid denominations.
pub fn is_all_gte<C>(a: &[C], b: &[C], parts: impl Fn(&C) -> (&str, &Int)) -> bool {
    b.is_empty()
        || (!a.is_empty()
            && b.iter().all(|coin| {
                let (d, n) = parts(coin);
                amount(a, d, &parts).map_or_else(|| !n.is_positive(), |v| v >= n)
            }))
}

/// SDK `Coins.IsAnyGT`. Only compare against nonzero amounts
/// in the second list. Both lists need valid denominations.
pub fn is_any_gt<C>(a: &[C], b: &[C], parts: impl Fn(&C) -> (&str, &Int)) -> bool {
    any(a, b, parts, |v, n| v > n)
}

/// SDK `Coins.IsAnyGTE`. Only compare against nonzero amounts
/// in the second list. Both lists need valid denominations.
pub fn is_any_gte<C>(a: &[C], b: &[C], parts: impl Fn(&C) -> (&str, &Int)) -> bool {
    any(a, b, parts, |v, n| v >= n)
}

fn any<C>(
    a: &[C],
    b: &[C],
    parts: impl Fn(&C) -> (&str, &Int),
    compare: impl Fn(&Int, &Int) -> bool,
) -> bool {
    !b.is_empty()
        && a.iter().any(|coin| {
            let (d, n) = parts(coin);
            amount(b, d, &parts).is_some_and(|v| !v.is_zero() && compare(n, v))
        })
}

/// Denomination coverage for two validated positive coin lists, in
/// strictly increasing order. Advance each iterator at most once per entry.
pub fn sorted_denoms_subset_of<'a, 'b>(
    subset: impl IntoIterator<Item = &'a str>,
    allowed: impl IntoIterator<Item = &'b str>,
) -> bool {
    let mut remaining = allowed.into_iter().peekable();
    subset.into_iter().all(|denom| {
        while remaining.next_if(|d| *d < denom).is_some() {}
        remaining.next_if(|d| *d == denom).is_some()
    })
}
