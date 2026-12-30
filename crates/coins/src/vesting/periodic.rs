//! Periodic account creation across the ante and message server phases.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::{convert::Infallible, fmt};

/// The host checks before allocating an account. Keep these reads in
/// keeper order, including when several checks would fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantCheck {
    /// Test whether the bank blocks the recipient.
    Blocked,
    /// Reject an already occupied address.
    Existing,
    /// Check each denomination's send policy.
    SendEnabled,
}

/// The first failure during periodic account creation. The host retains
/// its own coin errors and wraps time errors as required by its release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodicError<E = Infallible> {
    /// The keeper does not implement this message.
    Unsupported,
    /// Nonpositive start in seconds.
    Start(i64),
    /// Nonpositive duration of one period.
    Length {
        /// Zero-based period position.
        index: usize,
        /// Duration supplied in the request.
        seconds: i64,
    },
    /// Failure from the host's coin validator or accumulator.
    Amount(E),
    /// The account constructor rejected the final end time.
    End,
}

impl<E: fmt::Display> fmt::Display for PeriodicError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => f.write_str("Periodic vesting accounts are not supported"),
            Self::Start(start) => write!(
                f,
                "invalid start time of {start}, length must be greater than 0"
            ),
            Self::Length { index, seconds } => write!(
                f,
                "invalid period length of {seconds} in period {index}, length must be greater than 0"
            ),
            Self::Amount(e) => fmt::Display::fmt(e, f),
            Self::End => f.write_str("vesting start-time cannot be before end-time"),
        }
    }
}

impl<E: fmt::Display + fmt::Debug> std::error::Error for PeriodicError<E> {}

/// A periodic schedule after message validation. The stored end time is
/// checked only at account construction, after the bank and auth reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeriodicGrant {
    start: i64,
    end: i64,
    legacy: bool,
}

impl PeriodicGrant {
    /// Check periods in input order. In v0.46 the callback validates
    /// coins in `ValidateBasic`. Modern hosts validate and accumulate coins
    /// together in the message server. Discard any partial sums on error.
    ///
    /// # Errors
    /// Returns the first unsupported message, time or amount error.
    pub fn for_message<T, E>(
        sdk: SdkVersion,
        start: i64,
        periods: impl IntoIterator<Item = (i64, T)>,
        mut amount: impl FnMut(T) -> Result<(), E>,
    ) -> Result<Self, PeriodicError<E>> {
        let legacy = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => true,
            SdkVersion::Celestia(_) => return Err(PeriodicError::Unsupported),
            SdkVersion::OsmosisV0_50_14V30 | SdkVersion::UpstreamV0_53_9 => false,
        };
        if start < 1 {
            return Err(PeriodicError::Start(start));
        }
        let mut end = start;
        for (index, (seconds, coins)) in periods.into_iter().enumerate() {
            // Only v0.46 gives an invalid amount priority over a bad length.
            if seconds < 1 {
                if legacy {
                    amount(coins).map_err(PeriodicError::Amount)?;
                }
                return Err(PeriodicError::Length { index, seconds });
            }
            amount(coins).map_err(PeriodicError::Amount)?;
            // Go uses int64 arithmetic and compares only the final sum.
            end = end.wrapping_add(seconds);
        }
        Ok(Self { start, end, legacy })
    }

    /// Run these checks after validation and before allocating a number.
    /// On v0.46 sum the validated amounts after the address lookup.
    #[must_use]
    pub const fn checks(self) -> &'static [GrantCheck] {
        use GrantCheck::{Blocked, Existing, SendEnabled};
        if self.legacy {
            &[Existing, SendEnabled]
        } else {
            &[Blocked, Existing, SendEnabled]
        }
    }

    /// Call after allocating the base account in the transaction cache.
    ///
    /// # Errors
    /// Modern constructors reject a final end at or before the start.
    pub fn end_time(self) -> Result<i64, PeriodicError> {
        if !self.legacy && self.start >= self.end {
            return Err(PeriodicError::End);
        }
        Ok(self.end)
    }
}
