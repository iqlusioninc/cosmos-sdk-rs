//! Validation of classic `FungibleTokenPacketData` with the SDK integer parser.
use super::DenomError;
use crate::IbcGo;
use alloc::{
    borrow::Cow,
    string::{String, ToString},
};
use core::fmt;
use cosmos_sdk_math::Int;

/// First failed packet check. The caller adds the module error and ABCI code.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TransferError {
    /// The original amount cannot be represented by an SDK integer.
    InvalidAmount(String),
    /// A parsed zero or negative value. Preserve it for application diagnostics.
    NonPositive(Int),
    /// Empty or whitespace-only sender.
    BlankSender,
    /// Empty or whitespace-only receiver.
    BlankReceiver,
    /// The trace or the base denomination failed the selected host's checks.
    Denom(DenomError),
}

impl fmt::Display for TransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAmount(s) => {
                write!(f, "unable to parse transfer amount ({s}) into math.Int")
            }
            // Go's %d formats a pointer here. Keep only the stable message.
            Self::NonPositive(_) => f.write_str("amount must be strictly positive"),
            Self::BlankSender => f.write_str("sender address cannot be blank"),
            Self::BlankReceiver => f.write_str("receiver address cannot be blank"),
            Self::Denom(error) => error.fmt(f),
        }
    }
}

impl core::error::Error for TransferError {}

impl IbcGo {
    /// Check classic ICS-20 packet fields and return the parsed positive amount.
    /// Memo and receiver length limits belong to the outgoing message.
    ///
    /// # Errors
    /// Returns the first invalid amount, sender, receiver or denomination, in that order.
    pub fn validate_transfer_packet(
        self,
        denom: &str,
        amount: &str,
        sender: &str,
        receiver: &str,
    ) -> Result<Int, TransferError> {
        self.validate_transfer_packet_with(denom, amount, sender, receiver, |id| {
            Cow::Borrowed(id.as_bytes())
        })
    }

    /// Like [`Self::validate_transfer_packet`] with original Go bytes for hop identifiers.
    ///
    /// # Errors
    /// Returns the same ordered failure as [`Self::validate_transfer_packet`].
    pub fn validate_transfer_packet_with<'a>(
        self,
        denom: &'a str,
        amount: &str,
        sender: &str,
        receiver: &str,
        bytes: impl FnMut(&'a str) -> Cow<'a, [u8]>,
    ) -> Result<Int, TransferError> {
        let value =
            Int::parse(amount).map_err(|_| TransferError::InvalidAmount(amount.to_string()))?;
        if !value.is_positive() {
            return Err(TransferError::NonPositive(value));
        }
        if sender.trim().is_empty() {
            return Err(TransferError::BlankSender);
        }
        if receiver.trim().is_empty() {
            return Err(TransferError::BlankReceiver);
        }
        self.validate_transfer_denom_with(denom, bytes)
            .map_err(TransferError::Denom)?;
        Ok(value)
    }
}
