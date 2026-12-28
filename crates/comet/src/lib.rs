//! Verify adjacent `CometBFT` blocks for applications that use the
//! standard transaction data root and block-part encoding.
//!
//! The application chooses the network, checkpoint, clock and trust
//! period. Only the RPC and offline recording interface is shared with
//! the state proof reader. Raw RPC answers are untrusted.

pub mod chain;
pub mod source;
