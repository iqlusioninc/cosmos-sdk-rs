//! Classic IBC commitments, transfer denominations and store paths.
//!
//! Applications decode protobuf messages and select the host release. IBC
//! version 2 uses a different packet format and key space.
#![no_std]

extern crate alloc;

pub mod acknowledgement;
pub mod forward;
mod height;
pub mod host;
pub mod packet;
pub mod tendermint;
pub mod transfer;

pub use height::{Height, HeightError};

/// Effective ibc-go release family, independent of the Cosmos SDK.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IbcGo {
    /// Celestia v11 and Osmosis v33 use classic channel identifiers.
    V8,
    /// Gaia v29 also recognizes client identifiers in denomination paths.
    V10,
}
