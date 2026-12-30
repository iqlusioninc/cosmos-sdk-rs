//! Shape checks run before party validation. Totals include only valid,
//! positive coins accumulated in message order by the caller.

use crate::CoinTotals;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::fmt;

/// The bank module's count and sum errors, including a recovered v0.46 error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiSendError {
    /// At least one sender is required.
    NoInputs,
    /// At least one recipient is required.
    NoOutputs,
    /// The sums of the inputs and outputs differ.
    Mismatch,
    /// Modern keepers accept exactly one sender.
    MultipleSenders,
    /// The legacy SDK reached a pair with different denominations.
    LegacyDenominations(String, String),
}

impl MultiSendError {
    /// Return the registered bank code. A v0.46 panic belongs to the
    /// application's recovery handler and has no bank code.
    #[must_use]
    pub const fn code(&self) -> Option<u32> {
        match self {
            Self::NoInputs => Some(2),
            Self::NoOutputs => Some(3),
            Self::Mismatch => Some(4),
            Self::MultipleSenders => Some(9),
            Self::LegacyDenominations(..) => None,
        }
    }
}

impl fmt::Display for MultiSendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoInputs => f.write_str("no inputs to send transaction"),
            Self::NoOutputs => f.write_str("no outputs to send transaction"),
            Self::Mismatch => f.write_str("sum inputs != sum outputs"),
            Self::MultipleSenders => f.write_str("multiple senders not allowed"),
            Self::LegacyDenominations(a, b) => write!(f, "invalid coin denominations; {a}, {b}"),
        }
    }
}

impl std::error::Error for MultiSendError {}

const LEGACY: SdkVersion = SdkVersion::Celestia(CelestiaSdk::V0_46);

/// Check message counts before decoding party addresses or summing coins.
///
/// # Errors
///
/// Returns the first count error in the selected SDK's validation order.
pub fn check_multi_send_counts(
    sdk: SdkVersion,
    inputs: usize,
    outputs: usize,
) -> Result<(), MultiSendError> {
    if inputs == 0 {
        return Err(MultiSendError::NoInputs);
    }
    if sdk != LEGACY && inputs != 1 {
        return Err(MultiSendError::MultipleSenders);
    }
    if outputs == 0 {
        return Err(MultiSendError::NoOutputs);
    }
    Ok(())
}

/// Compare the totals after validating every input and output. Accumulate
/// the two sides separately so one side cannot cancel an overflow on the other.
///
/// # Errors
///
/// The legacy SDK checks the lengths first, then each pair in denomination
/// order. A prior amount mismatch short-circuits the denomination panic.
pub fn check_multi_send_totals(
    sdk: SdkVersion,
    inputs: CoinTotals,
    outputs: CoinTotals,
) -> Result<(), MultiSendError> {
    let inputs = inputs.into_iter();
    let outputs = outputs.into_iter();
    if inputs.len() != outputs.len() {
        return Err(MultiSendError::Mismatch);
    }
    for ((a, x), (b, y)) in inputs.zip(outputs) {
        if sdk == LEGACY && a != b {
            return Err(MultiSendError::LegacyDenominations(a, b));
        }
        if a != b || x != y {
            return Err(MultiSendError::Mismatch);
        }
    }
    Ok(())
}
