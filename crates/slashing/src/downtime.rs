//! Penalty execution after the keeper checks that the validator can be jailed.

use crate::{MissedBlocks, SigningInfo, SigningWindow};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use prost::Message;

/// Staking inputs for one missed-vote penalty. The power comes from the
/// previous commit, even when the validator has changed since then.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Downtime {
    height: i64,
    power: i64,
}

impl SigningWindow {
    /// Return a penalty only when both the height and miss thresholds are
    /// exceeded. The caller still checks the validator's current jail status.
    #[must_use]
    pub fn downtime(self, height: i64, missed: i64, power: i64) -> Option<Downtime> {
        self.distribution_height(height, missed)
            .map(|height| Downtime { height, power })
    }
}

/// Application operations for one validator. Keep writes in the calling
/// block's cache. Persist the signing record only after execution succeeds.
pub trait DowntimeKeeper {
    /// Store and staking errors.
    type Error;
    /// Timestamp used in the signing record.
    type Timestamp: Message + Default;
    /// Updated validator or a handle to it. Keepers that look up the
    /// validator by address when jailing it can return `()`.
    type Validator;

    /// Charge stake at the distribution height and emit the slash event.
    ///
    /// # Errors
    /// Return any failure to read, charge or prepare the validator for jail.
    fn slash(&mut self, height: i64, power: i64) -> Result<Self::Validator, Self::Error>;

    /// Call the staking jail operation on the post-slash validator.
    ///
    /// # Errors
    /// Return only the staking keeper's jail error. Some SDK releases
    /// ignore this result. Finish fallible local reads in `slash`.
    fn jail(&mut self, validator: Self::Validator) -> Result<(), Self::Error>;

    /// Compute the deadline from the current block time and jail duration.
    ///
    /// # Errors
    /// Return any failure to read the duration or calculate the deadline.
    fn jailed_until(&mut self) -> Result<Self::Timestamp, Self::Error>;

    /// Clear all missed votes for the validator, including the current vote.
    ///
    /// # Errors
    /// Return any error from clearing the application's vote records.
    fn clear_misses(&mut self) -> Result<(), Self::Error>;
}

impl Downtime {
    /// Execute the SDK's downtime branch in keeper order. A failed
    /// execution leaves the supplied signing record unchanged.
    ///
    /// # Errors
    /// Propagate errors from slashing, computing the deadline and clearing
    /// votes. Also propagate upstream v0.53.9 jail errors and any failure
    /// used by a legacy adapter to represent a Go panic.
    pub fn execute<K: DowntimeKeeper>(
        self,
        sdk: SdkVersion,
        keeper: &mut K,
        info: &mut SigningInfo<K::Timestamp>,
    ) -> Result<(), K::Error> {
        let validator = keeper.slash(self.height, self.power)?;
        let result = keeper.jail(validator);
        match sdk {
            // SDK v0.46 can only fail by panicking. Its Rust adapter must
            // stop if it reports that failure as an error.
            SdkVersion::UpstreamV0_53_9 | SdkVersion::Celestia(CelestiaSdk::V0_46) => result?,
            // Later forks ignore the ordinary jail error.
            SdkVersion::Celestia(_) | SdkVersion::OsmosisV0_50_14V30 => {}
        }
        let until = keeper.jailed_until()?;
        keeper.clear_misses()?;
        info.after_downtime(MissedBlocks::for_sdk(sdk), until);
        Ok(())
    }
}
