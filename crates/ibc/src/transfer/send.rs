//! Outgoing ICS-20 transfers. The keeper must use the denomination
//! representation of its IBC release when deciding what backs the packet.

use super::{escrow_address, sender_chain_is_source};

/// Movement of the sender's local bank coins before packet dispatch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SendAction {
    /// Transfer to this channel address and increase the total for the local denomination.
    Escrow([u8; 20]),
    /// Move returning vouchers to the transfer module and burn them.
    Burn,
}

impl SendAction {
    /// ibc-go v8 compares a literal prefix on the resolved packet path.
    /// Look up a local voucher hash before calling this method.
    #[must_use]
    pub fn from_v8_path(port: &str, channel: &str, full_path: &str) -> Self {
        if sender_chain_is_source(port, channel, full_path) {
            Self::Escrow(escrow_address(port, channel))
        } else {
            Self::Burn
        }
    }

    /// ibc-go v10 compares only the first recorded hop. Pass `None` for
    /// an empty trace, even when the base starts with a port and channel.
    #[must_use]
    pub fn from_v10_hop(port: &str, channel: &str, first_hop: Option<(&str, &str)>) -> Self {
        if first_hop == Some((port, channel)) {
            Self::Burn
        } else {
            Self::Escrow(escrow_address(port, channel))
        }
    }
}
