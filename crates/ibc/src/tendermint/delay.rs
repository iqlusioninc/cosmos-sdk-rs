//! ICS-07 time and height checks before packet proof verification.

use crate::Height;

/// Elapsed time and blocks required by the local connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Delay {
    /// Nanoseconds after storing the consensus state.
    pub time_nanos: u64,
    /// Blocks after storing the consensus state.
    pub blocks: u64,
}

/// Metadata lookup and delay errors. Hosts supply the proof height in
/// missing-record messages and retain their own store error type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelayError<E> {
    /// A lookup or host height calculation failed.
    Source(E),
    /// No processed time was recorded at the requested height.
    MissingTime,
    /// No processed height was recorded at the requested height.
    MissingHeight,
    /// The host clock has not reached the required timestamp.
    Time {
        /// Current host time in nanoseconds.
        current: u64,
        /// First admissible timestamp in nanoseconds.
        required: u64,
    },
    /// The host has not reached the required block height.
    Height {
        /// Current host height.
        current: Height,
        /// First admissible host height.
        required: Height,
    },
}

impl Delay {
    /// Compute the block bound with ibc-go's floating-point division.
    /// A zero expected block time disables only the block check.
    /// The out-of-range conversion follows Go on amd64 on every Rust target.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "ibc-go converts both uint64 values to float64 before rounding up"
    )]
    pub fn from_connection(time_nanos: u64, expected_block_nanos: u64) -> Self {
        let blocks = if expected_block_nanos == 0 {
            0
        } else {
            // Floor plus the fractional remainder gives ceil without
            // requiring a platform math library in this no_std crate.
            let ratio = time_nanos as f64 / expected_block_nanos as f64;
            let whole = ratio as u64;
            // The largest inputs with a one-nanosecond block can round to
            // 2^64. No f64 represents u64::MAX, so the saturated cast
            // identifies exactly this case. Pin the Go amd64 result.
            if whole == u64::MAX {
                1 << 63
            } else {
                whole + u64::from((whole as f64) < ratio)
            }
        };
        Self { time_nanos, blocks }
    }

    /// Check elapsed time before height, skipping unused metadata.
    /// Each lookup must read the processing metadata for the same client
    /// and proof height. The processing height is on the local chain.
    /// Callers must still verify the packet against its trusted root.
    ///
    /// # Errors
    /// Returns the first store error, missing record or unmet delay.
    pub fn verify<S: ?Sized, E>(
        self,
        state: &mut S,
        now_nanos: u64,
        processed_time: impl FnOnce(&mut S) -> Result<Option<u64>, E>,
        processed_height: impl FnOnce(&mut S) -> Result<Option<Height>, E>,
        current_height: impl FnOnce(&mut S) -> Result<Height, E>,
    ) -> Result<(), DelayError<E>> {
        if self.time_nanos != 0 {
            let time = processed_time(state)
                .map_err(DelayError::Source)?
                .ok_or(DelayError::MissingTime)?;
            // Both counters add as uint64 in ibc-go. Equality is valid.
            let required = time.wrapping_add(self.time_nanos);
            if now_nanos < required {
                return Err(DelayError::Time {
                    current: now_nanos,
                    required,
                });
            }
        }
        if self.blocks != 0 {
            let height = processed_height(state)
                .map_err(DelayError::Source)?
                .ok_or(DelayError::MissingHeight)?;
            let current = current_height(state).map_err(DelayError::Source)?;
            let required = Height::new(
                height.revision_number,
                height.revision_height.wrapping_add(self.blocks),
            );
            if current < required {
                return Err(DelayError::Height { current, required });
            }
        }
        Ok(())
    }
}
