//! Distribution keeper history access and reward period transitions.
use cosmos_sdk_math::MathError;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

use crate::{DecCoin, add};

/// Whether internal reward calculations require the historical record to
/// exist. Public lookups still return the empty protobuf value when absent.
#[must_use]
pub const fn requires_history(sdk: SdkVersion) -> bool {
    matches!(sdk, SdkVersion::UpstreamV0_53_9)
}

/// The current period in the executing distribution keeper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    sdk: SdkVersion,
    number: u64,
}

/// Failures while folding a period's per-token rewards into history.
/// The application decides how to represent a Go panic or a keeper error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeriodError<E> {
    /// Decrementing the reference count of the previous record failed.
    Release(E),
    /// The SDK lets the decimal addition panic.
    Panic(MathError),
    /// The SDK recovers a decimal addition panic into a keeper error.
    Recovered(MathError),
}

impl Period {
    /// Use the number from the validator's current rewards.
    #[must_use]
    pub const fn new(sdk: SdkVersion, number: u64) -> Self {
        Self { sdk, number }
    }

    /// Previous historical key, with Go unsigned subtraction.
    #[must_use]
    pub const fn previous(self) -> u64 {
        self.number.wrapping_sub(1)
    }

    /// Period for the cleared current rewards, with Go unsigned addition.
    #[must_use]
    pub const fn next(self) -> u64 {
        self.number.wrapping_add(1)
    }

    /// Add the current per-token increase to the previous cumulative ratio.
    /// The caller reads history first, then performs the metered reference
    /// count update in `release`. The next historical record and the
    /// cleared current rewards are written only on success.
    ///
    /// # Errors
    /// Returns the first operation that failed, in Go keeper order.
    /// Celestia v0.52.12 and v0.53.11 add before releasing the reference.
    pub fn close<E>(
        self,
        previous: &[DecCoin],
        increase: &[DecCoin],
        release: impl FnOnce(u64) -> Result<(), E>,
    ) -> Result<Vec<DecCoin>, PeriodError<E>> {
        if matches!(
            self.sdk,
            SdkVersion::Celestia(CelestiaSdk::V0_52_12 | CelestiaSdk::V0_53_11)
        ) {
            let ratio = add(previous, increase).map_err(PeriodError::Recovered)?;
            release(self.previous()).map_err(PeriodError::Release)?;
            Ok(ratio)
        } else {
            release(self.previous()).map_err(PeriodError::Release)?;
            add(previous, increase).map_err(PeriodError::Panic)
        }
    }
}
