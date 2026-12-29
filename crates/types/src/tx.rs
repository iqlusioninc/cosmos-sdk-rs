//! Transaction wrapper, expiry and memo rules from x/auth.
//!
//! The caller supplies the execution phase. The initial block's `CheckTx`
//! validates against that block, before the first commit advances the tip.

mod basic;
pub use basic::{BasicError, Fee, FeeAmount, MAX_GAS_WANTED, validate_basic};

use core::fmt;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Which block the SDK is checking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Execute in the current block.
    Deliver,
    /// Check against the last committed header for the next block.
    CheckTx,
    /// Check against the header of the first block before it commits.
    InitialCheckTx,
}

/// Rules of the SDK linked by the executing application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules(SdkVersion);

/// Context to add to the SDK transaction timeout height error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeightExpired {
    /// Original signed header height, also used in Go's diagnostic.
    pub height: i64,
    /// Transaction's last valid block.
    pub timeout: u64,
}

impl fmt::Display for HeightExpired {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "block height: {}, timeout height: {}",
            self.height, self.timeout
        )
    }
}

impl core::error::Error for HeightExpired {}

/// Context to add to the SDK memo size error. Go counts bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoTooLong {
    /// Auth parameter `MaxMemoCharacters`.
    pub limit: u64,
    /// Original wire length of the memo in bytes.
    pub length: u64,
}

impl fmt::Display for MemoTooLong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "maximum number of characters is {} but received {} characters",
            self.limit, self.length
        )
    }
}

impl core::error::Error for MemoTooLong {}

impl Rules {
    /// Select the linked SDK independently of the chain's app version.
    #[must_use]
    pub const fn for_sdk(sdk: SdkVersion) -> Self {
        Self(sdk)
    }

    fn checks_next_block(self, phase: Phase) -> bool {
        matches!(
            self.0,
            SdkVersion::UpstreamV0_53_9 | SdkVersion::Celestia(CelestiaSdk::V0_53_11)
        ) && phase == Phase::CheckTx
    }

    /// Check the height limit without adding one to the header height.
    /// Zero disables the timeout. Go converts the height to uint64.
    ///
    /// # Errors
    ///
    /// Returns the height diagnostic when this transaction is too late.
    pub fn check_height(
        self,
        phase: Phase,
        height: i64,
        timeout: u64,
    ) -> Result<(), HeightExpired> {
        let current = height.cast_unsigned();
        if timeout != 0
            && (current > timeout || (current == timeout && self.checks_next_block(phase)))
        {
            return Err(HeightExpired { height, timeout });
        }
        Ok(())
    }

    /// Check normalized (Unix seconds, nanoseconds) pairs. Only upstream v0.53.9
    /// inspects this field. It exempts Go's zero time and the entire
    /// first second of 1970, including nonzero fractional seconds.
    #[must_use]
    pub fn timestamp_expired(self, phase: Phase, now: (i64, i32), timeout: (i64, i32)) -> bool {
        matches!(self.0, SdkVersion::UpstreamV0_53_9)
            && timeout != (-62_135_596_800, 0)
            && timeout.0 != 0
            && (timeout < now || (timeout == now && self.checks_next_block(phase)))
    }

    /// Check the wire byte length and report the SDK diagnostic for
    /// an oversized memo. Reading the limit can incur gas. Only v0.46
    /// performs that read when the memo is empty.
    ///
    /// # Errors
    ///
    /// Propagates the caller's parameter lookup error unchanged.
    pub fn memo_excess<E>(
        self,
        bytes: usize,
        read_limit: impl FnOnce() -> Result<u64, E>,
    ) -> Result<Option<MemoTooLong>, E> {
        if bytes == 0 && !matches!(self.0, SdkVersion::Celestia(CelestiaSdk::V0_46)) {
            return Ok(None);
        }
        let length = bytes as u64;
        let limit = read_limit()?;
        Ok((length > limit).then_some(MemoTooLong { limit, length }))
    }
}
