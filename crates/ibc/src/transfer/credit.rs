//! ICS-20 bank calls after a packet has been decoded. The caller owns
//! the message cache, amount, addresses, denomination and event encoding.

use super::{ReceiveAction, escrow_address};
use crate::IbcGo;

/// Why the transfer keeper is crediting an account on this chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Deliver an incoming packet to its receiver.
    Receipt,
    /// Return funds to the original sender after a timeout or error.
    Refund,
}

/// A bank or transfer operation for one coin in the application's cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Increase supply and credit the transfer module.
    Mint,
    /// v8 uses the bank keeper's module-to-account method.
    SendFromModule,
    /// v10 sends directly from the transfer module's address.
    SendFromAddress,
    /// Release existing tokens from the supplied escrow account.
    Unescrow([u8; 20]),
    /// Decrease the transfer store's aggregate escrow for the denomination.
    ReduceEscrow,
}

/// Errors preserve the keeper's context, including the distinction between
/// a failed packet and a failed payout of a previously minted refund.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// Propagate the underlying keeper error unchanged.
    Keeper(E),
    /// Add the incoming voucher mint context.
    ReceiptMint(E),
    /// Add the original receiver to the incoming payment error.
    ReceiptSend(E),
    /// Go panics on a failed send after minting a refund.
    RefundSend(E),
    /// Add the unescrow context to the failed bank transfer.
    Unescrow(E),
}

impl<E> Error<E> {
    /// Extract the underlying error for replay callers that stop on any
    /// failure without producing a packet acknowledgement.
    pub fn into_inner(self) -> E {
        match self {
            Self::Keeper(e)
            | Self::ReceiptMint(e)
            | Self::ReceiptSend(e)
            | Self::RefundSend(e)
            | Self::Unescrow(e) => e,
        }
    }
}

/// A receipt or refund with the local action selected from the wire path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Credit {
    /// IBC keeper, independent of the bank's SDK release.
    pub host: IbcGo,
    /// Receipt or refund.
    pub flow: Flow,
    /// Mint a voucher or release a prior escrow.
    pub action: ReceiveAction,
}

impl Credit {
    /// Test the transfer keeper's own block list before registration or
    /// payment. v8 checks only returning tokens on receipt. Its module
    /// payout still performs the bank keeper's separate address check.
    pub fn blocked(
        self,
        recipient: &[u8],
        module: &[u8],
        is_blocked: impl FnOnce(&[u8]) -> bool,
    ) -> bool {
        match self.host {
            IbcGo::V8 => {
                self.flow == Flow::Receipt
                    && self.action == ReceiveAction::Unescrow
                    && is_blocked(recipient)
            }
            IbcGo::V10 => recipient != module && is_blocked(recipient),
        }
    }

    /// Run the bank calls in order. Use the destination port and channel
    /// on receipt, and the source on refund. A new incoming voucher must
    /// have been registered before calling this method.
    ///
    /// # Errors
    ///
    /// Return the first failed operation. The caller discards its cache
    /// on any error, including failure to update the aggregate escrow.
    pub fn execute<E>(
        self,
        channel: (&str, &str),
        mut apply: impl FnMut(Operation) -> Result<(), E>,
    ) -> Result<(), Error<E>> {
        match self.action {
            ReceiveAction::Unescrow => {
                let account = escrow_address(channel.0, channel.1);
                apply(Operation::Unescrow(account)).map_err(Error::Unescrow)?;
                apply(Operation::ReduceEscrow).map_err(Error::Keeper)
            }
            ReceiveAction::Mint => {
                apply(Operation::Mint).map_err(|err| match self.flow {
                    Flow::Receipt => Error::ReceiptMint(err),
                    Flow::Refund => Error::Keeper(err),
                })?;
                let send = match self.host {
                    IbcGo::V8 => Operation::SendFromModule,
                    IbcGo::V10 => Operation::SendFromAddress,
                };
                apply(send).map_err(|err| match self.flow {
                    Flow::Receipt => Error::ReceiptSend(err),
                    Flow::Refund => Error::RefundSend(err),
                })
            }
        }
    }
}
