//! Last validator power and total-power writes at staking `EndBlock`.
//!
//! The application owns the power index, status transitions and ABCI keys.
//! Feed this module the final selected power once per operator in keeper order.

use cosmos_sdk_math::{Int, Result};
use cosmos_sdk_version::SdkVersion;
use prost::{DecodeError, Message};

/// Previous power as retained by the keeper's last-validator iterator.
#[derive(Debug)]
pub enum LastPower {
    /// Earlier keepers compare the stored `Int64Value` bytes directly.
    Encoded(Vec<u8>),
    /// SDK v0.53 compares decoded powers.
    Decoded(i64),
}

impl LastPower {
    /// Load the record when iterating the last validator set. A v0.53
    /// decoding error occurs here, even for a validator that later leaves.
    ///
    /// # Errors
    /// Returns a decoding error for malformed v0.53 records.
    pub fn from_store(sdk: SdkVersion, bytes: Vec<u8>) -> std::result::Result<Self, DecodeError> {
        match sdk {
            SdkVersion::Celestia(_) | SdkVersion::OsmosisV0_50_14V30 => Ok(Self::Encoded(bytes)),
            SdkVersion::UpstreamV0_53_9 => i64::decode(bytes.as_slice()).map(Self::Decoded),
        }
    }

    /// Bind the numeric index value to the same bytes used for comparison.
    ///
    /// # Errors
    /// Returns a decoding error for malformed stored power bytes.
    pub fn indexed(self) -> std::result::Result<IndexedPower, DecodeError> {
        let value = match &self {
            Self::Encoded(raw) => i64::decode(raw.as_slice())?,
            Self::Decoded(n) => *n,
        };
        Ok(IndexedPower {
            previous: self,
            value,
        })
    }
}

/// Committed power of an existing bonded validator during sparse replay.
#[derive(Debug)]
pub struct IndexedPower {
    previous: LastPower,
    value: i64,
}

impl IndexedPower {
    /// Power used to verify the validator record and existing index entry.
    #[must_use]
    pub fn value(&self) -> i64 {
        self.value
    }
}

/// Recompute total power from the complete selected set.
#[derive(Debug, Default)]
pub struct PowerUpdates {
    total: Int,
    changed: bool,
}

impl PowerUpdates {
    /// Add a selected validator, including an unchanged one. A return value
    /// of `Some` is both the new last-power record and the signal to emit the
    /// corresponding ABCI update.
    ///
    /// # Errors
    /// Returns a math error if the selected power sum exceeds the SDK integer bound.
    pub fn select(&mut self, previous: Option<&LastPower>, power: i64) -> Result<Option<Vec<u8>>> {
        self.record(previous, power, &Int::from_i64(power))
    }

    fn record(
        &mut self,
        previous: Option<&LastPower>,
        power: i64,
        contribution: &Int,
    ) -> Result<Option<Vec<u8>>> {
        self.total = self.total.checked_add(contribution)?;
        let encoded = power.encode_to_vec();
        let changed = match previous {
            None => true,
            Some(LastPower::Encoded(raw)) => raw != &encoded,
            Some(LastPower::Decoded(last)) => *last != power,
        };
        self.changed |= changed;
        Ok(changed.then_some(encoded))
    }

    /// An operator left the active set. Its power was excluded from the sum
    /// and the caller sends a zero-power update.
    pub fn removed(&mut self) {
        self.changed = true;
    }

    /// Write last total power whenever any validator update was emitted,
    /// including when individual changes cancel out.
    #[must_use]
    pub fn finish(self) -> Option<Int> {
        self.changed.then_some(self.total)
    }
}

/// Replay an unchanged bonded membership from a subset of final records.
/// The caller verifies each committed power against the operator's index.
#[derive(Debug, Default)]
pub struct PowerDelta(PowerUpdates);

impl PowerDelta {
    /// Replace an existing bonded power after validating its index entry.
    ///
    /// # Errors
    /// Returns a math error if the accumulated delta exceeds the SDK integer bound.
    pub fn replace(&mut self, previous: &IndexedPower, power: i64) -> Result<Option<Vec<u8>>> {
        let delta = Int::from_i64(power).checked_sub(&Int::from_i64(previous.value))?;
        self.0.record(Some(&previous.previous), power, &delta)
    }

    /// Add the returned delta to committed power and write that total.
    /// `None` skips both the read and write of last total power.
    #[must_use]
    pub fn finish(self) -> Option<Int> {
        self.0.finish()
    }
}
