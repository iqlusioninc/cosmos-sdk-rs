//! Missed blocks, signing records and equivocation evidence.
//!
//! A layout selects the key and position rules. An application still owns
//! address validation, gas accounting, writes, events and the staking operations.
#![no_std]

extern crate alloc;

mod chunk;
mod downtime;
pub mod evidence;
#[cfg(feature = "params")]
pub mod params;
mod signing;
mod vote;

use alloc::vec::Vec;
use core::num::TryFromIntError;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

pub use chunk::{CHUNK_BITS, CHUNK_BYTES, Chunk, InvalidChunk};
pub use downtime::{Downtime, DowntimeKeeper};
pub use signing::SigningInfo;
pub use vote::{SigningWindow, VoteUpdate};

/// Storage strategy for a validator's missed votes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissedBlocks {
    /// SDK v0.46 stores one protobuf `BoolValue` per position.
    BitArray,
    /// The collections-era Celestia fork migrated bitmaps to prefix 0x12.
    CelestiaBitmap,
    /// Upstream v0.53 retains the 0x02 prefix for chunks.
    UpstreamBitmap,
    /// Osmosis uses 0x10 and a cursor relative to the validator start height.
    OsmosisBitmap,
}

/// Index within the signed-block window and the offset to persist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Zero-based circular index in the signed-block window.
    pub index: i64,
    /// Next value of `ValidatorSigningInfo.index_offset`.
    pub next_offset: i64,
}

impl MissedBlocks {
    /// Derive the layout from the executing binary's SDK.
    #[must_use]
    pub const fn for_sdk(sdk: SdkVersion) -> Self {
        match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => Self::BitArray,
            SdkVersion::Celestia(_) => Self::CelestiaBitmap,
            SdkVersion::UpstreamV0_53_9 => Self::UpstreamBitmap,
            SdkVersion::OsmosisV0_50_14V30 => Self::OsmosisBitmap,
        }
    }

    /// Prefix of the validator's missed votes. Sharing a prefix does not
    /// imply that two releases interpret the values in the same way.
    #[must_use]
    pub const fn prefix(self) -> u8 {
        match self {
            Self::BitArray | Self::UpstreamBitmap => 0x02,
            Self::CelestiaBitmap => 0x12,
            Self::OsmosisBitmap => 0x10,
        }
    }

    /// Number of votes represented by a single stored value.
    #[must_use]
    pub const fn votes_per_key(self) -> i64 {
        match self {
            Self::BitArray => 1,
            Self::CelestiaBitmap | Self::UpstreamBitmap | Self::OsmosisBitmap => CHUNK_BITS,
        }
    }

    /// Position used to account for a vote. Preserve Go's signed offset
    /// arithmetic. A zero window or an invalid relative height has no position.
    #[must_use]
    pub fn position(self, window: i64, height: i64, start: i64, offset: i64) -> Option<Position> {
        if window == 0 {
            return None;
        }
        let (cursor, next_offset) = match self {
            Self::OsmosisBitmap => {
                let age = height.checked_sub(start)?;
                if age < 0 {
                    return None;
                }
                (age, offset)
            }
            Self::BitArray | Self::CelestiaBitmap | Self::UpstreamBitmap => {
                (offset, offset.wrapping_add(1))
            }
        };
        Some(Position {
            index: cursor.wrapping_rem(window),
            next_offset,
        })
    }

    /// Prefix for all missed-vote records of one validator.
    ///
    /// # Errors
    ///
    /// A consensus address must fit into the SDK's one-byte length field.
    pub fn validator_prefix(self, consensus: &[u8]) -> Result<Vec<u8>, TryFromIntError> {
        let address = cosmos_sdk_store::length_prefixed(consensus)?;
        Ok(cosmos_sdk_store::address_key(self.prefix(), &address))
    }

    /// Key for the vote at a window index. SDK v0.46 appends the individual
    /// index. Bitmap stores append the containing chunk number.
    ///
    /// # Errors
    ///
    /// Returns an error for an address longer than 255 bytes.
    pub fn key(self, consensus: &[u8], index: i64) -> Result<Vec<u8>, TryFromIntError> {
        let mut key = self.validator_prefix(consensus)?;
        key.extend_from_slice(&(index / self.votes_per_key()).to_le_bytes());
        Ok(key)
    }
}
