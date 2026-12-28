//! Classic IBC commitments, transfer denominations and store paths.
//!
//! Applications decode protobuf messages and select the host release. IBC
//! version 2 uses a different packet format and key space.
#![no_std]

extern crate alloc;

pub mod forward;
pub mod host;
pub mod packet;
pub mod tendermint;
pub mod transfer;

/// Effective ibc-go release family, independent of the Cosmos SDK.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IbcGo {
    /// Celestia v11 and Osmosis v33 use classic channel identifiers.
    V8,
    /// Gaia v29 also recognizes client identifiers in denomination paths.
    V10,
}

/// An ICS-02 height, compared by revision number and then revision height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Height {
    /// Chain revision number.
    pub revision_number: u64,
    /// Block height within the revision.
    pub revision_height: u64,
}

impl Height {
    /// Create a height using both protobuf fields, including zero values.
    #[must_use]
    pub const fn new(revision_number: u64, revision_height: u64) -> Self {
        Self {
            revision_number,
            revision_height,
        }
    }

    /// Whether both fields are zero. A zero timeout height disables the height check.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.revision_number == 0 && self.revision_height == 0
    }
}
