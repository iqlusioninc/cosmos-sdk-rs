//! Register a factory denomination in the selected message server's order.
//!
//! The application authenticates the sender and owns rollback, the parameter
//! codec, SDK errors, bank metadata encoding and events. This keeper sequences
//! reads, payment and writes, including the Osmosis metadata recheck.

use alloc::string::String;
use cosmos_sdk_version::TokenFactoryVersion;

use crate::DenomRules;

/// Parameters decoded by the application from the active keeper store.
pub struct Cost<F> {
    /// Absent when the stored fee decodes to a nil coin list.
    pub fee: Option<F>,
    /// Additional gas charged after payment. Zero skips this charge.
    pub gas: u64,
    /// The standalone module's community funding capability. Osmosis
    /// always funds the pool and does not consult this capability.
    pub community_pool: bool,
}

/// Ordered bank operations for the creation fee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeeAction {
    /// Fund the community pool from the creator's account.
    Fund,
    /// Transfer from the creator to the token factory account.
    Debit,
    /// Burn the fee from the token factory account.
    Burn,
}

/// Application services used by the creation keeper.
pub trait Keeper {
    /// Error returned by the application, including a gas limit failure.
    type Error;
    /// Fee in the application's coin representation.
    type Fee;

    /// Check the raw subdenomination for an existing supply key.
    ///
    /// # Errors
    /// Return a failed supply lookup, including a missing state proof.
    fn has_supply(&mut self, subdenom: &str) -> Result<bool, Self::Error>;
    /// Test the bank metadata entry for the full denomination.
    ///
    /// # Errors
    /// Return any store or metadata decoding error.
    fn has_metadata(&mut self, denom: &str) -> Result<bool, Self::Error>;
    /// Read the current creation parameters.
    ///
    /// # Errors
    /// Return an unreadable or malformed parameter record.
    fn cost(&mut self) -> Result<Cost<Self::Fee>, Self::Error>;
    /// Apply one fee operation to the current message cache.
    ///
    /// # Errors
    /// Return the bank or community pool error, including insufficient funds.
    fn pay(&mut self, action: FeeAction, creator: &str, fee: &Self::Fee)
    -> Result<(), Self::Error>;
    /// Charge the explicit fee-independent creation gas.
    ///
    /// # Errors
    /// Return an error when the charge exceeds the transaction allowance.
    fn consume_gas(&mut self, amount: u64) -> Result<(), Self::Error>;
    /// Create one exponent-zero unit. Use the full denomination for the
    /// base, display, name and symbol.
    ///
    /// # Errors
    /// Return a failed metadata encoding or bank write.
    fn install_metadata(&mut self, denom: &str) -> Result<(), Self::Error>;
    /// Set the initial administrator to the creator.
    ///
    /// # Errors
    /// Return any authority validation or storage error.
    fn set_admin(&mut self, denom: &str, admin: &str) -> Result<(), Self::Error>;
    /// Index the new denomination under the original creator.
    ///
    /// # Errors
    /// Return a failed creator index write.
    fn index(&mut self, creator: &str, denom: &str) -> Result<(), Self::Error>;
}

/// First failed validation or application operation.
#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// The subdenomination already has a native supply entry.
    Native,
    /// The full token denomination cannot be constructed.
    Invalid(super::Error),
    /// Bank metadata already exists for the full denomination.
    Exists,
    /// Error raised by the caller's keeper.
    Keeper(E),
}

impl<E> From<E> for Error<E> {
    fn from(err: E) -> Self {
        Self::Keeper(err)
    }
}

/// Run the selected factory's creation keeper for an authenticated creator.
///
/// # Errors
///
/// Stops on the first failing check, payment, charge or write. The caller
/// must discard the message cache on failure.
pub fn execute<K: Keeper>(
    version: TokenFactoryVersion,
    rules: DenomRules,
    creator: &str,
    subdenom: &str,
    keeper: &mut K,
) -> Result<String, Error<K::Error>> {
    let osmosis = match version {
        TokenFactoryVersion::CosmosV0_53_5 => false,
        TokenFactoryVersion::OsmosisV33_0_0 => true,
    };
    if osmosis && keeper.has_supply(subdenom)? {
        return Err(Error::Native);
    }
    let denom = super::create(rules, creator, subdenom).map_err(Error::Invalid)?;
    if keeper.has_metadata(&denom)? {
        return Err(Error::Exists);
    }
    let cost = keeper.cost()?;
    if let Some(fee) = cost.fee {
        if osmosis || cost.community_pool {
            keeper.pay(FeeAction::Fund, creator, &fee)?;
        } else {
            keeper.pay(FeeAction::Debit, creator, &fee)?;
            keeper.pay(FeeAction::Burn, creator, &fee)?;
        }
    }
    if cost.gas != 0 {
        keeper.consume_gas(cost.gas)?;
    }
    if !osmosis || !keeper.has_metadata(&denom)? {
        keeper.install_metadata(&denom)?;
    }
    keeper.set_admin(&denom, creator)?;
    keeper.index(creator, &denom)?;
    Ok(denom)
}
