//! Slashing keys indexed by a length-prefixed consensus address.
//! Missed vote records use separate release-specific layouts.

/// Validator availability counters and jail state.
pub const SIGNING_INFO: u8 = 0x01;

/// Consensus public key removed when the validator leaves staking.
pub const ADDR_PUBKEY: u8 = 0x03;
