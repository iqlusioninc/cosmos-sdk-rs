//! Standard vesting accounts in x/auth. The application owns validation,
//! storage and coin encoding. All times are Unix seconds.

mod balances;
mod creation;
mod grant;
mod periodic;

pub use balances::{Amounts, BalanceError, locked, unvested};
pub use creation::{GrantCheck, GrantKind, UnsupportedGrant};
pub use grant::{Grant, GrantError};
pub use periodic::{PeriodicError, PeriodicGrant};

use cosmos_sdk_math::{Int, LegacyDec, MathError, Result};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::collections::BTreeMap;
use std::fmt;

/// Timing of an account's original coins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schedule {
    /// Vest linearly between two times.
    Continuous {
        /// Start time, exclusive.
        start: i64,
        /// Time at which all coins are available.
        end: i64,
    },
    /// Vest the entire amount at once.
    Delayed {
        /// First unlocked second.
        end: i64,
    },
    /// Vest a sequence of independently denominated payments.
    Periodic {
        /// Start of the first period.
        start: i64,
        /// Release the original amount at and after this time.
        end: i64,
    },
    /// Never release the original balance.
    Permanent,
}

/// A release decision shared by all denominations in one account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Release {
    /// The SDK returns an empty slice.
    None,
    /// Use the original coins directly.
    Full,
    /// Apply the scalar to every original coin, including rounded zeros.
    Fraction(Scalar),
    /// Sum only this many leading periods.
    Periods(usize),
}

/// Elapsed time divided by the duration, rounded at SDK decimal precision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scalar(LegacyDec);

impl Scalar {
    /// Match the SDK's separate multiplication and round-to-even operations.
    ///
    /// # Errors
    /// Returns the first SDK decimal or integer overflow.
    pub fn apply(&self, amount: &Int) -> Result<Int> {
        amount.to_legacy_dec().checked_mul(&self.0)?.round_int()
    }
}

impl Schedule {
    /// Evaluate the window before inspecting individual periods. Pass an
    /// empty iterator for schedules without periods.
    ///
    /// # Errors
    /// Returns a decimal error if the continuous scalar cannot be computed.
    pub fn release(self, now: i64, lengths: impl IntoIterator<Item = i64>) -> Result<Release> {
        Ok(match self {
            Self::Permanent => Release::None,
            Self::Delayed { end } => {
                if now < end {
                    Release::None
                } else {
                    Release::Full
                }
            }
            Self::Continuous { start, .. } | Self::Periodic { start, .. } if now <= start => {
                Release::None
            }
            Self::Continuous { end, .. } | Self::Periodic { end, .. } if now >= end => {
                Release::Full
            }
            Self::Continuous { start, end } => {
                // Go performs the timestamp arithmetic in signed int64.
                let elapsed = LegacyDec::new(now.wrapping_sub(start));
                let duration = LegacyDec::new(end.wrapping_sub(start));
                Release::Fraction(Scalar(elapsed.checked_quo(&duration)?))
            }
            Self::Periodic { mut start, .. } => {
                let mut completed = 0;
                for length in lengths {
                    if now.wrapping_sub(start) < length {
                        break;
                    }
                    start = start.wrapping_add(length);
                    completed += 1;
                }
                Release::Periods(completed)
            }
        })
    }

    /// Update one original denomination on a reward payment. Only the
    /// collections-era Celestia fork implements this extension. A zero
    /// original balance cannot introduce a new denomination.
    ///
    /// # Errors
    /// Returns an integer overflow when the enlarged schedule is too large.
    pub fn reward(self, sdk: SdkVersion, now: i64, original: &Int, amount: &Int) -> Result<Int> {
        let eligible = matches!(
            self, Self::Continuous { end, .. } | Self::Delayed { end } if now < end
        );
        match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46)
            | SdkVersion::OsmosisV0_50_14V30
            | SdkVersion::UpstreamV0_53_9 => Ok(original.clone()),
            SdkVersion::Celestia(_) if eligible && !original.is_zero() => {
                original.checked_add(amount)
            }
            SdkVersion::Celestia(_) => Ok(original.clone()),
        }
    }
}

/// Tracked delegation balances for one denomination.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delegated {
    /// Delegated from the unvested balance.
    pub vesting: Int,
    /// Delegated from freely spendable coins.
    pub free: Int,
}

/// Recoverable equivalents of the Go delegation tracking failures.
#[derive(Debug)]
pub enum TrackingError {
    /// Invalid delegation amount or balance.
    InvalidDelegation,
    /// No coins to refund.
    ZeroRefund,
    /// An SDK arithmetic error.
    Arithmetic(MathError),
}

impl From<MathError> for TrackingError {
    fn from(error: MathError) -> Self {
        Self::Arithmetic(error)
    }
}

impl fmt::Display for TrackingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDelegation => {
                f.write_str("delegation attempt with zero coins or insufficient funds")
            }
            Self::ZeroRefund => f.write_str("undelegation attempt with zero coins"),
            Self::Arithmetic(error) => f.write_str(&error.panic_message()),
        }
    }
}

impl std::error::Error for TrackingError {}

impl Delegated {
    /// Unvested coins still locked in the bank account.
    ///
    /// # Errors
    /// Returns the subtraction error for an inconsistent signed balance.
    pub fn locked(&self, unvested: &Int) -> Result<Int> {
        unvested.checked_sub(unvested.min(&self.vesting))
    }

    /// Delegate locked coins first. The caller supplies the bank balance
    /// before debit and the unvested amount at the current block time.
    ///
    /// # Errors
    /// Rejects zero or insufficient funds and reports arithmetic overflow.
    pub fn delegate(
        &self,
        balance: &Int,
        unvested: &Int,
        amount: &Int,
    ) -> std::result::Result<Self, TrackingError> {
        if !amount.is_positive() || balance < amount {
            return Err(TrackingError::InvalidDelegation);
        }
        let locked = self.locked(unvested)?;
        let from_vesting = amount.min(&locked);
        Ok(Self {
            vesting: self.vesting.checked_add(from_vesting)?,
            free: self.free.checked_add(&amount.checked_sub(from_vesting)?)?,
        })
    }

    /// Deduct a refund from delegated free coins first. An exchange-rate
    /// change can make a refund larger than both tracked balances together.
    ///
    /// # Errors
    /// Rejects nonpositive amounts and reports arithmetic overflow.
    pub fn undelegate(&self, amount: &Int) -> std::result::Result<Self, TrackingError> {
        if !amount.is_positive() {
            return Err(TrackingError::ZeroRefund);
        }
        let free = amount.min(&self.free);
        let remaining = amount.checked_sub(free)?;
        Ok(Self {
            free: self.free.checked_sub(free)?,
            vesting: self
                .vesting
                .checked_sub(std::cmp::min(&remaining, &self.vesting))?,
        })
    }
}

/// Delegated vesting and free balances indexed together by denomination.
/// The application decodes its coin type once and only installs the new
/// lists when every requested change has succeeded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelegatedCoins(BTreeMap<String, Delegated>);

impl DelegatedCoins {
    /// Track the bank debit against the balance before delegation and the
    /// unvested coins at block time. Both lookups use the SDK coin order.
    /// Each payment sees the delegated balances from earlier payments.
    ///
    /// # Errors
    /// Reject zero payments, insufficient balances and arithmetic overflow
    /// without returning a partial update.
    pub fn delegate<C>(
        vesting: Amounts,
        free: Amounts,
        balance: &[C],
        unvested: &[C],
        payment: &[C],
        parts: impl Fn(&C) -> (&str, &Int),
    ) -> std::result::Result<Self, TrackingError> {
        let zero = Int::zero();
        let changes = payment.iter().map(|coin| {
            let (denom, amount) = parts(coin);
            (denom, (denom, amount))
        });
        Self::track(vesting, free, changes, |current, (denom, amount)| {
            current.delegate(
                crate::integer::amount(balance, denom, &parts).unwrap_or(&zero),
                crate::integer::amount(unvested, denom, &parts).unwrap_or(&zero),
                amount,
            )
        })
    }

    /// Track a bank refund, consuming delegated free coins first.
    ///
    /// # Errors
    /// Reject a zero refund or arithmetic overflow.
    pub fn undelegate<'a>(
        vesting: Amounts,
        free: Amounts,
        refund: impl IntoIterator<Item = (&'a str, &'a Int)>,
    ) -> std::result::Result<Self, TrackingError> {
        Self::track(vesting, free, refund, Delegated::undelegate)
    }

    /// Apply changes in input order to the decoded SDK balances. Each change
    /// observes earlier updates to its denomination. The caller validates the
    /// original SDK coin lists and supplies the per-denomination accounting.
    ///
    /// # Errors
    /// Returns the first tracking error, discarding any staged updates.
    pub fn track<'a, T, E>(
        vesting: impl IntoIterator<Item = (String, Int)>,
        free: impl IntoIterator<Item = (String, Int)>,
        changes: impl IntoIterator<Item = (&'a str, T)>,
        mut apply: impl FnMut(&Delegated, T) -> std::result::Result<Delegated, E>,
    ) -> std::result::Result<Self, E> {
        let mut tracked = BTreeMap::<String, Delegated>::new();
        for (denom, value) in vesting {
            tracked.entry(denom).or_default().vesting = value;
        }
        for (denom, value) in free {
            tracked.entry(denom).or_default().free = value;
        }
        for (denom, change) in changes {
            let state = tracked.entry(denom.to_owned()).or_default();
            *state = apply(state, change)?;
        }
        Ok(Self(tracked))
    }

    /// Return vesting, then free coins in SDK order, omitting zero entries.
    pub fn into_coins<C>(self, mut coin: impl FnMut(String, Int) -> C) -> (Vec<C>, Vec<C>) {
        let mut vesting = Vec::new();
        let mut free = Vec::new();
        for (denom, state) in self.0 {
            if !state.vesting.is_zero() {
                vesting.push(coin(denom.clone(), state.vesting));
            }
            if !state.free.is_zero() {
                free.push(coin(denom, state.free));
            }
        }
        (vesting, free)
    }
}
