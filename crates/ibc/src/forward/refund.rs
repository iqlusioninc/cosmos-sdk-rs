//! Bank movement for a failed, refundable packet after the final attempt.
use super::Middleware;
use crate::transfer::Trace;

/// The bank operation that reverses both legs of the forwarded transfer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RefundAction {
    /// Move the token between the two escrow accounts. The total is unchanged.
    MoveEscrow,
    /// Send the outgoing escrow to the transfer module, burn, then subtract
    /// the amount from total escrow. The incoming transfer minted this voucher.
    BurnEscrow,
    /// Mint the voucher burned on send, pay the original escrow account,
    /// then increase total escrow.
    MintToEscrow,
}

/// The token and operation selected before the original acknowledgement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Refund<'a> {
    /// The local token keeps the complete trace. Callers with their own
    /// Go string representation can render the voucher using its bytes.
    pub trace: Trace<'a>,
    /// Movement of the packet amount between module and escrow accounts.
    pub action: RefundAction,
}

impl Middleware {
    /// Select the refund path for an error acknowledgement or exhausted retry.
    ///
    /// Pass the outgoing source and original destination as (port, channel)
    /// pairs. Resolve any local voucher hash before passing the full path.
    /// The outgoing leg takes precedence when both channels are the same.
    #[must_use]
    pub fn refund<'a>(
        self,
        outgoing: (&str, &str),
        incoming: (&str, &str),
        full_path: &'a str,
    ) -> Refund<'a> {
        let trace = self.host.parse_denom(full_path);
        let action = if !self.host.was_escrowed(outgoing, full_path, trace) {
            RefundAction::MintToEscrow
        } else if !self.host.was_escrowed(incoming, full_path, trace) {
            RefundAction::BurnEscrow
        } else {
            RefundAction::MoveEscrow
        };
        Refund { trace, action }
    }
}
