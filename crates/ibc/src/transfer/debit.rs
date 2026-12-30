//! Outgoing ICS-20 bank policy and movement of local tokens.

use super::SendAction;
use crate::IbcGo;

impl IbcGo {
    /// Run the bank send-enabled check and the transfer keeper's sender
    /// policy after checking transfer parameters and decoding the sender.
    /// Keep coin construction in the bank callback when it can fail. The
    /// caller resolves channels and packet data at its release's own stage.
    ///
    /// # Errors
    ///
    /// Stop at the first error in keeper order. A blocked sender on v10
    /// never reaches the bank check.
    pub fn check_send<C: ?Sized, T, E>(
        self,
        context: &mut C,
        bank: impl FnOnce(&mut C) -> Result<T, E>,
        sender: impl FnOnce(&mut C) -> Result<(), E>,
    ) -> Result<T, E> {
        match self {
            Self::V8 => {
                let coin = bank(context)?;
                sender(context)?;
                Ok(coin)
            }
            Self::V10 => {
                sender(context)?;
                bank(context)
            }
        }
    }
}

/// Operations on a single resolved token before dispatching the packet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    /// Send local bank coins to the channel's escrow account.
    Escrow([u8; 20]),
    /// Add the payment to the aggregate escrow for this denomination.
    IncreaseEscrow,
    /// Send returning vouchers from the account to the transfer module.
    SendToModule,
    /// Burn the vouchers the transfer module has just received.
    Burn,
}

/// Error boundary of the transfer keeper's bank debit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error<E> {
    /// Return this error to the caller.
    Keeper(E),
    /// ibc-go panics if the burn fails after the module received the coins.
    Burn(E),
}

impl<E> Error<E> {
    /// Unwrap the cause for callers which abort replay in either case.
    pub fn into_inner(self) -> E {
        match self {
            Self::Keeper(error) | Self::Burn(error) => error,
        }
    }
}

impl SendAction {
    /// Apply the transfer in the caller's message cache. Use the same
    /// resolved amount and local denomination for both operations.
    ///
    /// # Errors
    ///
    /// On any error the caller must discard the cache. A failed payment
    /// cannot reach the burn or escrow update.
    pub fn debit<E>(
        self,
        mut apply: impl FnMut(Operation) -> Result<(), E>,
    ) -> Result<(), Error<E>> {
        match self {
            Self::Escrow(address) => {
                apply(Operation::Escrow(address)).map_err(Error::Keeper)?;
                apply(Operation::IncreaseEscrow).map_err(Error::Keeper)
            }
            Self::Burn => {
                apply(Operation::SendToModule).map_err(Error::Keeper)?;
                apply(Operation::Burn).map_err(Error::Burn)
            }
        }
    }
}
