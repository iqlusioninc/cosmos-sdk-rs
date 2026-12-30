//! Check grant availability before decoding addresses. Run bank and
//! account checks after validating the fields the host checks up front.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::fmt;

/// The three creation messages in the SDK vesting service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantKind {
    /// Continuous and delayed vesting use the same message.
    Timed,
    /// A permanent lock has no end.
    Permanent,
    /// Amounts vest according to the supplied periods.
    Periodic,
}

/// A request rejected at the entry to a Celestia message server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedGrant {
    /// The permanent lock message is disabled.
    Permanent,
    /// The periodic account message is disabled.
    Periodic,
}

impl fmt::Display for UnsupportedGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Permanent => "Permanent locked accounts are not supported",
            Self::Periodic => "Periodic vesting accounts are not supported",
        })
    }
}
impl std::error::Error for UnsupportedGrant {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Order {
    Standard,
    LegacyPeriodic,
    Periodic,
}

impl Order {
    pub(super) const fn checks(self) -> &'static [GrantCheck] {
        use GrantCheck::{Blocked, Existing, SendEnabled};
        match self {
            Self::Standard => &[SendEnabled, Blocked, Existing],
            Self::LegacyPeriodic => &[Existing, SendEnabled],
            Self::Periodic => &[Blocked, Existing, SendEnabled],
        }
    }
}

impl GrantKind {
    pub(super) const fn order(self, sdk: SdkVersion) -> Result<Order, UnsupportedGrant> {
        match (self, sdk) {
            (Self::Timed, _)
            | (
                Self::Permanent,
                SdkVersion::Celestia(CelestiaSdk::V0_46)
                | SdkVersion::OsmosisV0_50_14V30
                | SdkVersion::UpstreamV0_53_9,
            ) => Ok(Order::Standard),
            (Self::Periodic, SdkVersion::Celestia(CelestiaSdk::V0_46)) => Ok(Order::LegacyPeriodic),
            (Self::Permanent, SdkVersion::Celestia(_)) => Err(UnsupportedGrant::Permanent),
            (Self::Periodic, SdkVersion::Celestia(_)) => Err(UnsupportedGrant::Periodic),
            (Self::Periodic, SdkVersion::OsmosisV0_50_14V30 | SdkVersion::UpstreamV0_53_9) => {
                Ok(Order::Periodic)
            }
        }
    }

    /// Select the keeper checks for this message in their execution order.
    /// A disabled message fails before the first address or coin check.
    ///
    /// # Errors
    /// Returns the SDK diagnostic for a disabled creation message.
    pub fn checks(self, sdk: SdkVersion) -> Result<&'static [GrantCheck], UnsupportedGrant> {
        self.order(sdk).map(Order::checks)
    }
}

/// The host checks before allocating an account. Keep these reads in
/// keeper order, including when several checks would fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantCheck {
    /// Test whether the bank blocks the recipient.
    Blocked,
    /// Reject an already occupied address.
    Existing,
    /// Check each denomination's send policy.
    SendEnabled,
}
