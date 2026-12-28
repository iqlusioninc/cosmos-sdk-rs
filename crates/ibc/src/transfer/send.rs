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

/// The source of the bank and packet amount for a classic ICS-20 send.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SendAmount {
    /// Transfer the original message amount. Skip the balance lookup.
    Specified,
    /// v8 substitutes the total bank balance. The bank still checks locked coins.
    TotalBalance,
    /// v10 substitutes the spendable balance and rejects zero before building a packet.
    SpendableBalance,
}

impl crate::IbcGo {
    /// Select the amount after the SDK parsed and validated the token.
    /// Pass the canonical base-ten representation. Only 2^256 - 1 is special.
    #[must_use]
    pub fn send_amount(self, canonical: &str) -> SendAmount {
        const UNBOUNDED: &str =
            "115792089237316195423570985008687907853269984665640564039457584007913129639935";
        if canonical != UNBOUNDED {
            return SendAmount::Specified;
        }
        match self {
            Self::V8 => SendAmount::TotalBalance,
            Self::V10 => SendAmount::SpendableBalance,
        }
    }
}

impl SendAmount {
    /// Amount for `ibc_transfer`. The v8 keeper changes a copy of the
    /// token, so its message server still reports the original limit.
    /// Both versions put the bank amount in the outgoing packet.
    #[must_use]
    pub fn event_amount<'a>(self, requested: &'a str, bank: &'a str) -> &'a str {
        match self {
            Self::Specified | Self::TotalBalance => requested,
            Self::SpendableBalance => bank,
        }
    }
}
