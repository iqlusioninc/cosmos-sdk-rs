//! Vote accounting shared by the validator signature handlers.

use crate::{CHUNK_BITS, Chunk, InvalidChunk, MissedBlocks};

/// Writes for one observed vote before any downtime penalty or reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoteUpdate {
    /// New value of the signing info's missed-block counter.
    pub counter: i64,
    /// Write the bit array entry or bitmap chunk only when the bit changes.
    pub write_vote: bool,
    /// Offset-based SDKs also persist signing info when only the cursor moves.
    pub write_signing_info: bool,
}

impl MissedBlocks {
    /// Replace a vote in the window. The caller owns the metered reads and
    /// writes. In particular, a second read before setting a changed bit
    /// can be observable to the gas meter.
    #[must_use]
    pub const fn record(self, counter: i64, previous: bool, missed: bool) -> VoteUpdate {
        self.update(counter, missed, previous != missed)
    }

    /// Record a vote in a decoded bitmap at a full window index.
    /// The caller chooses the decoder and supplies the chunk for that index.
    ///
    /// # Errors
    /// Rejects a negative index or a release that uses individual booleans.
    pub fn record_bitmap(
        self,
        chunk: &mut Chunk,
        index: i64,
        counter: i64,
        missed: bool,
    ) -> Result<VoteUpdate, InvalidChunk> {
        if index < 0 || matches!(self, Self::BitArray) {
            return Err(InvalidChunk);
        }
        let bit = usize::try_from(index % CHUNK_BITS).map_err(|_| InvalidChunk)?;
        let changed = chunk.set(bit, missed)?;
        Ok(self.update(counter, missed, changed))
    }

    const fn update(self, counter: i64, missed: bool, changed: bool) -> VoteUpdate {
        let counter = match (changed, missed) {
            (false, _) => counter,
            (true, true) => counter.wrapping_add(1),
            (true, false) => counter.wrapping_sub(1),
        };
        VoteUpdate {
            counter,
            write_vote: changed,
            write_signing_info: changed || !matches!(self, Self::OsmosisBitmap),
        }
    }
}

/// Downtime parameters for one bonded validator. The keeper converts the
/// chain's signing fraction to an integer before applying the threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SigningWindow {
    /// Height at which the validator began signing.
    pub start_height: i64,
    /// Number of blocks tracked by the circular window.
    pub size: i64,
    /// Minimum number of signed votes, after SDK rounding.
    pub min_signed: i64,
}

impl SigningWindow {
    /// Height used to determine the stake subject to a downtime penalty.
    /// Both comparisons are strict. Go's signed sums can wrap even for a
    /// positive window. The vote concerns the preceding block and the
    /// validator update delay is one block for these SDK versions.
    #[must_use]
    pub const fn distribution_height(self, height: i64, missed: i64) -> Option<i64> {
        let min_height = self.start_height.wrapping_add(self.size);
        let max_missed = self.size.wrapping_sub(self.min_signed);
        if height > min_height && missed > max_missed {
            Some(height.wrapping_sub(2))
        } else {
            None
        }
    }
}
