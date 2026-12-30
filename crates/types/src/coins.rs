//! Ordered checks for SDK coin lists before sorting or removing zeroes.

use crate::{DenomError, DenomRules};
use alloc::{format, string::String};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Look up a coin using the midpoint choices of `sdk.Coins.Find`.
/// The SDK expects sorted denominations. Keep the original order and
/// return on the first equality even when the caller has raw coins.
///
/// Denomination validation, when required, belongs to the caller.
pub fn find<'a, C>(
    mut coins: &'a [C],
    target: &str,
    mut denom: impl FnMut(&'a C) -> &'a str,
) -> Option<&'a C> {
    use core::cmp::Ordering;

    // Each comparison discards at least half of the remaining entries.
    while !coins.is_empty() {
        let mid = coins.len() / 2;
        let coin = &coins[mid];
        match target.cmp(denom(coin)) {
            Ordering::Less => coins = &coins[..mid],
            Ordering::Equal => return Some(coin),
            Ordering::Greater => coins = &coins[mid + 1..],
        }
    }
    None
}

/// The first error observed by the SDK when validating raw coins.
#[derive(Debug, PartialEq, Eq)]
pub enum CoinError<'a, E> {
    /// The denomination or its position is invalid.
    Denom(&'a str, DenomError),
    /// The decoded amount is zero or negative.
    NonPositive {
        /// Denomination as it appeared in the message.
        denom: &'a str,
        /// Position in the original coin list, starting at zero.
        index: usize,
    },
    /// The application could not check the sign, for example on a nil SDK integer.
    Amount(E),
}

impl<E> CoinError<'_, E> {
    /// Render the Go validation message. Only a nonpositive first coin
    /// needs the full coin text supplied by the application.
    ///
    /// # Errors
    ///
    /// Returns a failed sign check unchanged.
    pub fn into_message(self, first: impl FnOnce() -> String) -> Result<String, E> {
        Ok(match self {
            Self::Denom(d, DenomError::Length | DenomError::Syntax) => {
                format!("invalid denom: {d}")
            }
            Self::Denom(d, DenomError::Duplicate) => format!("duplicate denomination {d}"),
            Self::Denom(d, DenomError::Unsorted) => format!("denomination {d} is not sorted"),
            Self::NonPositive { index: 0, .. } => {
                format!("coin {} amount is not positive", first())
            }
            Self::NonPositive { denom, .. } => format!("coin {denom} amount is not positive"),
            Self::Amount(e) => return Err(e),
        })
    }
}

/// Validate coins in the given order, without sorting or coalescing them.
/// The empty list is valid. Callers enforce message-specific minimum counts.
/// The denomination accessor must return the original text on each call.
///
/// # Errors
///
/// Stops at the first invalid denomination, ordering failure, or nonpositive
/// amount. A malformed denomination takes precedence over its amount.
pub fn validate<'a, C, E>(
    sdk: SdkVersion,
    coins: &'a [C],
    denom: impl Fn(&'a C) -> &'a str,
    mut positive: impl FnMut(&'a C) -> Result<bool, E>,
) -> Result<(), CoinError<'a, E>> {
    let rules = DenomRules::for_sdk(sdk);
    let mut previous = "";
    for (index, coin) in coins.iter().enumerate() {
        let d = denom(coin);
        if let Err(reason) = rules.validate_next(previous, d) {
            // v0.46 checked a set of all prior denominations. The prefix
            // passed every check and is strictly sorted. An earlier match
            // can only change the first descending entry's diagnostic.
            let reason = if reason == DenomError::Unsorted
                && sdk == SdkVersion::Celestia(CelestiaSdk::V0_46)
                && find(&coins[..index], d, &denom).is_some()
            {
                DenomError::Duplicate
            } else {
                reason
            };
            return Err(CoinError::Denom(d, reason));
        }
        if !positive(coin).map_err(CoinError::Amount)? {
            return Err(CoinError::NonPositive { denom: d, index });
        }
        previous = d;
    }
    Ok(())
}
