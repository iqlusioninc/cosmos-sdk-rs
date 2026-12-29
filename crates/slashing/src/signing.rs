//! State persisted by x/slashing across validator set changes.

use crate::{Position, VoteUpdate};
use alloc::string::String;
use prost::Message;

/// SDK `ValidatorSigningInfo`. The timestamp stays in the application's
/// protobuf type. Go always writes field 4, including an empty Unix epoch.
#[derive(Clone, PartialEq, Message)]
pub struct SigningInfo<T: Message + Default> {
    /// Consensus address (bech32).
    #[prost(string, tag = "1")]
    pub address: String,
    /// Height of the most recent bond.
    #[prost(int64, tag = "2")]
    pub start_height: i64,
    /// Index offset into the signed blocks window.
    #[prost(int64, tag = "3")]
    pub index_offset: i64,
    /// Earliest time at which a jailed validator may return.
    #[prost(message, required, tag = "4")]
    pub jailed_until: T,
    /// True for a permanently jailed validator.
    #[prost(bool, tag = "5")]
    pub tombstoned: bool,
    /// Number of misses in the current window.
    #[prost(int64, tag = "6")]
    pub missed_blocks_counter: i64,
}

impl<T: Message + Default> SigningInfo<T> {
    /// Apply the slashing keeper's `AfterValidatorBonded` hook. A returning
    /// validator keeps its stored address and all jail and vote fields.
    ///
    /// # Errors
    /// Propagates address conversion failures on the first bond.
    pub fn after_bond<E>(
        previous: Option<Self>,
        height: i64,
        unix_epoch: T,
        address: impl FnOnce() -> Result<String, E>,
    ) -> Result<Self, E> {
        if let Some(mut info) = previous {
            info.start_height = height;
            return Ok(info);
        }
        Ok(Self {
            address: address()?,
            start_height: height,
            index_offset: 0,
            jailed_until: unix_epoch,
            tombstoned: false,
            missed_blocks_counter: 0,
        })
    }

    /// Advance the cursor and counter together. The caller applies the
    /// appropriate vote and signing-info writes from the same update.
    pub fn record_vote(&mut self, position: Position, update: VoteUpdate) {
        self.index_offset = position.next_offset;
        self.missed_blocks_counter = update.counter;
    }

    /// Clear the cursor and counter when the keeper clears the vote window.
    pub fn reset_misses(&mut self) {
        self.index_offset = 0;
        self.missed_blocks_counter = 0;
    }
}
