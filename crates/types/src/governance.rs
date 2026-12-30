//! Byte limits in the x/gov keeper.

use cosmos_sdk_version::SdkVersion;

/// Keeper error with the length of the first field that failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LengthError {
    /// Metadata or title exceeds the configured maximum (gov code 15).
    Metadata(usize),
    /// Summary exceeds forty times the configured maximum (gov code 22).
    Summary(usize),
}

/// The SDK sets the field rules. The application configures the byte maximum.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    sdk: SdkVersion,
    metadata_bytes: u64,
}

impl Limits {
    /// A zero configuration selects `gov.DefaultConfig` in every release.
    #[must_use]
    pub const fn new(sdk: SdkVersion, configured_bytes: usize) -> Self {
        let metadata_bytes = if configured_bytes == 0 {
            255
        } else {
            configured_bytes as u64
        };
        Self {
            sdk,
            metadata_bytes,
        }
    }

    /// Check vote or proposal metadata using its original Go byte length.
    ///
    /// # Errors
    ///
    /// Returns `LengthError::Metadata` when the field exceeds the limit.
    pub const fn check_metadata(self, bytes: usize) -> Result<(), LengthError> {
        if bytes as u64 > self.metadata_bytes {
            return Err(LengthError::Metadata(bytes));
        }
        Ok(())
    }

    /// Check the raw field lengths after the initial deposit checks. Go
    /// checks metadata first, then summary, then title. The title shares
    /// the metadata error. SDK v0.46 proposals have only metadata.
    ///
    /// # Errors
    ///
    /// Returns the first rejected length in keeper order.
    pub fn check_proposal(
        self,
        metadata_bytes: usize,
        title_bytes: usize,
        summary_bytes: usize,
    ) -> Result<(), LengthError> {
        self.check_metadata(metadata_bytes)?;
        if self.sdk.has_proposal_text() {
            // Match the Go keeper's uint64 multiplication.
            if summary_bytes as u64 > self.metadata_bytes.wrapping_mul(40) {
                return Err(LengthError::Summary(summary_bytes));
            }
            self.check_metadata(title_bytes)?;
        }
        Ok(())
    }
}
