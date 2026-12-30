//! Account timing chosen by the x/auth vesting message server.

use super::Schedule;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::fmt;

/// A validated `MsgCreateVestingAccount` window, in Unix seconds.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Grant {
    /// The stored continuous start. A delayed account has no start.
    pub start: Option<i64>,
    /// The end time supplied in the message.
    pub end: i64,
}

/// The first invalid time field, before wrapping with the SDK request error.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum GrantError {
    /// This SDK requires a positive explicit start.
    Start,
    /// End times must be positive in all supported versions.
    End,
    /// The end must follow the start supplied in the message.
    Order,
}

impl fmt::Display for GrantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Start => "invalid start time",
            Self::End => "invalid end time",
            Self::Order => "invalid start and end time (must be start < end)",
        })
    }
}

impl std::error::Error for GrantError {}

impl Grant {
    /// Select the stored window after parsing the addresses and amount.
    /// Only Celestia messages include a start. Other hosts ignore that
    /// argument and start continuous vesting at the current block time.
    ///
    /// # Errors
    /// Returns the message server's first time error, even for delayed grants.
    /// The legacy keeper compares the raw start before applying its fallback.
    pub fn for_message(
        sdk: SdkVersion,
        start: i64,
        end: i64,
        block_time: i64,
        delayed: bool,
    ) -> Result<Self, GrantError> {
        let legacy = sdk == SdkVersion::Celestia(CelestiaSdk::V0_46);
        if matches!(sdk, SdkVersion::Celestia(_)) && !legacy && start <= 0 {
            return Err(GrantError::Start);
        }
        if end <= 0 {
            return Err(GrantError::End);
        }
        let effective_start = match sdk {
            SdkVersion::Celestia(_) if end <= start => return Err(GrantError::Order),
            SdkVersion::Celestia(CelestiaSdk::V0_46) if start == 0 => block_time,
            SdkVersion::Celestia(_) => start,
            SdkVersion::OsmosisV0_50_14V30 | SdkVersion::UpstreamV0_53_9 => block_time,
        };
        Ok(Self {
            start: (!delayed).then_some(effective_start),
            end,
        })
    }

    /// Convert the grant into the schedule used for release accounting.
    #[must_use]
    pub const fn schedule(self) -> Schedule {
        match self.start {
            Some(start) => Schedule::Continuous {
                start,
                end: self.end,
            },
            None => Schedule::Delayed { end: self.end },
        }
    }
}
