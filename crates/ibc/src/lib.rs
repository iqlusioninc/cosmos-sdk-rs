//! Classic IBC commitments, transfer denominations and store paths.
//!
//! Applications decode protobuf messages and select the host release. IBC
//! version 2 uses a different packet format and key space.
#![no_std]

extern crate alloc;

pub mod acknowledgement;
pub mod client;
pub mod commitment;
pub mod events;
pub mod forward;
mod height;
pub mod host;
mod jsonpb;
pub mod packet;
pub mod replay;
pub mod revision;
pub mod tendermint;
pub mod transfer;
mod wire;

pub use cosmos_sdk_version::IbcVersion;
pub use height::{Height, HeightError};

/// Effective ibc-go release family, independent of the Cosmos SDK.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IbcGo {
    /// Celestia v11 and Osmosis v33 use classic channel identifiers.
    V8,
    /// Gaia v29 also recognizes client identifiers in denomination paths.
    V10,
}

impl IbcGo {
    /// Select shared host rules for an exact module revision. The legacy
    /// v6 driver has no matching v8 or v10 host implementation.
    #[must_use]
    pub const fn for_release(release: IbcVersion) -> Option<Self> {
        match release {
            IbcVersion::CelestiaV6_3_0 => None,
            IbcVersion::UpstreamV8_7_0
            | IbcVersion::CelestiaV8_7_2
            | IbcVersion::CelestiaV8_7_3
            | IbcVersion::CelestiaV8_8_0
            | IbcVersion::UpstreamV8_8_0 => Some(Self::V8),
            IbcVersion::UpstreamV10_7_0 => Some(Self::V10),
        }
    }

    /// Whether a channel state allows `RecvPacket` or `WriteAcknowledgement`.
    ///
    /// `state` is the IBC channel-state protobuf integer. OPEN is 3,
    /// FLUSHING is 5, and FLUSHCOMPLETE is 6. ibc-go v8 accepts all three.
    /// ibc-go v10 accepts only OPEN. Unknown and future values are rejected.
    #[must_use]
    pub const fn allows_inbound_packet_channel_state(self, state: i32) -> bool {
        const OPEN: i32 = 3;
        const FLUSHING: i32 = 5;
        const FLUSHCOMPLETE: i32 = 6;

        match self {
            Self::V8 => state == OPEN || state == FLUSHING || state == FLUSHCOMPLETE,
            Self::V10 => state == OPEN,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_ibc_has_no_modern_host_default() {
        assert_eq!(IbcGo::for_release(IbcVersion::CelestiaV6_3_0), None);
        for v in [
            IbcVersion::UpstreamV8_7_0,
            IbcVersion::CelestiaV8_7_2,
            IbcVersion::CelestiaV8_7_3,
            IbcVersion::CelestiaV8_8_0,
            IbcVersion::UpstreamV8_8_0,
        ] {
            assert_eq!(IbcGo::for_release(v), Some(IbcGo::V8));
        }
        assert_eq!(
            IbcGo::for_release(IbcVersion::UpstreamV10_7_0),
            Some(IbcGo::V10)
        );
    }
}
