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
        let trace = self.host().parse_denom(full_path);
        let action = if !self.host().was_escrowed(outgoing, full_path, trace) {
            RefundAction::MintToEscrow
        } else if !self.host().was_escrowed(incoming, full_path, trace) {
            RefundAction::BurnEscrow
        } else {
            RefundAction::MoveEscrow
        };
        Refund { trace, action }
    }
}

/// Bank calls made by the keeper before it acknowledges an incoming packet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RefundOperation {
    /// Pay the incoming escrow directly from the outgoing escrow.
    MoveEscrow,
    /// Deposit the outgoing escrow with the transfer module.
    SendToModule,
    /// Burn the deposit. Both keepers panic if this operation fails.
    Burn,
    /// Subtract the burned amount from total escrow.
    DecreaseEscrow,
    /// Mint previously burned vouchers in the transfer module.
    Mint,
    /// Pay those vouchers from the module to the incoming escrow.
    PayEscrow,
    /// Add the restored vouchers to total escrow.
    IncreaseEscrow,
}

impl RefundAction {
    /// Execute the selected bank calls in keeper order. Write the original
    /// acknowledgement only on success, in the same message cache.
    ///
    /// # Errors
    ///
    /// Return the first failing operation's error. The host supplies the
    /// panic mapping for a failed burn and discards all tentative writes.
    pub fn apply<E>(self, mut run: impl FnMut(RefundOperation) -> Result<(), E>) -> Result<(), E> {
        use RefundOperation as Op;
        match self {
            Self::MoveEscrow => run(Op::MoveEscrow),
            Self::BurnEscrow => {
                run(Op::SendToModule)?;
                run(Op::Burn)?;
                run(Op::DecreaseEscrow)
            }
            Self::MintToEscrow => {
                run(Op::Mint)?;
                run(Op::PayEscrow)?;
                run(Op::IncreaseEscrow)
            }
        }
    }
}
