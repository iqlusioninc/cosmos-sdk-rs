//! Reward periods and slash events accumulated before a stake reduction.
use cosmos_sdk_math::LegacyDec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use prost::Message;

/// The historical record needs a second reference while the slash is live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetainError<E> {
    /// A normal error returned by the Go keeper.
    Returned(E),
    /// A Go panic or failure of a local prerequisite. Never discard it.
    Fatal(E),
}

/// Failure to record a validator slash in the distribution module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashError<E> {
    /// The Go keeper panics before looking up the validator.
    InvalidFraction,
    /// Error from a keeper operation.
    Keeper(E),
}

/// Operations on the validator whose rewards are being updated.
/// Use the pre-slash token count when closing the current period.
pub trait SlashKeeper {
    /// The application's store or keeper error.
    type Error;

    /// Increment the reward period and return the number just closed.
    ///
    /// # Errors
    /// Return any validator lookup or period transition failure.
    fn close_period(&mut self) -> Result<u64, Self::Error>;

    /// Acquire one reference to the historical rewards for the slash.
    ///
    /// # Errors
    /// Distinguish returned errors from panics and failed prerequisites.
    fn retain_period(&mut self, period: u64) -> Result<(), RetainError<Self::Error>>;

    /// Persist the encoded event under the validator, height and period.
    ///
    /// # Errors
    /// Return any failure to store the event.
    fn write_event(&mut self, height: u64, period: u64, value: Vec<u8>) -> Result<(), Self::Error>;
}

#[derive(Message)]
struct ValidatorSlashEvent {
    #[prost(uint64, tag = "1")]
    validator_period: u64,
    #[prost(string, tag = "2")]
    fraction: String,
}

/// Encode a distribution slash event, including the zero decimal as "0".
/// Importers can use this without advancing the reward period.
#[must_use]
pub fn slash_event_value(period: u64, fraction: &LegacyDec) -> Vec<u8> {
    ValidatorSlashEvent {
        validator_period: period,
        fraction: fraction.as_scaled().to_string(),
    }
    .encode_to_vec()
}

/// Execute the distribution hook before staking removes the validator's tokens.
/// Use the current block height here. The staking infraction can be older.
///
/// # Errors
/// Reject a fraction outside the closed unit interval. Propagate period
/// and event failures. Only the forks that ignore the return value from
/// `incrementReferenceCount` continue on a returned retention error.
pub fn record_slash<K: SlashKeeper>(
    sdk: SdkVersion,
    height: i64,
    fraction: &LegacyDec,
    keeper: &mut K,
) -> Result<(), SlashError<K::Error>> {
    if fraction.is_negative() || *fraction > LegacyDec::one() {
        return Err(SlashError::InvalidFraction);
    }
    let period = keeper.close_period().map_err(SlashError::Keeper)?;
    match keeper.retain_period(period) {
        Ok(()) => {}
        Err(RetainError::Fatal(error)) => return Err(SlashError::Keeper(error)),
        Err(RetainError::Returned(error)) => match sdk {
            // v0.46 has no recoverable error path on this call.
            SdkVersion::Celestia(CelestiaSdk::V0_46) | SdkVersion::UpstreamV0_53_9 => {
                return Err(SlashError::Keeper(error));
            }
            SdkVersion::Celestia(_) | SdkVersion::OsmosisV0_50_14V30 => {}
        },
    }
    let value = slash_event_value(period, fraction);
    keeper
        .write_event(height.cast_unsigned(), period, value)
        .map_err(SlashError::Keeper)
}
