//! Token factory message-server order for one validated coin.
//!
//! The caller owns the denom, amount, SDK context and rollback. A failed
//! mint can leave a module credit in that context until it is discarded.

use cosmos_sdk_version::TokenFactoryVersion;

/// Requested change to the supply of the denomination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Mint to the factory and pay the recipient.
    Mint,
    /// Transfer into the factory and burn that balance.
    Burn,
}

/// Application check performed before deconstructing a burn denomination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurnCheck<'a> {
    /// An explicit source requires the standalone keeper's capability,
    /// including when the sender named their own account.
    RequireBurnFrom,
    /// The Osmosis message server looks up the address text as raw bytes
    /// before the bank action decodes it.
    TextAccount(&'a [u8]),
}

/// Operations on the application context for the current coin.
pub trait Keeper {
    /// Application error, returned unchanged.
    type Error;
    /// Decoded bank address.
    type Address;

    /// # Errors
    /// Reject missing bank metadata or a failed lookup.
    fn check_metadata(&mut self) -> Result<(), Self::Error>;

    /// # Errors
    /// Reject an unauthorized sender or a failed authority read.
    fn check_admin(&mut self, sender: &str) -> Result<(), Self::Error>;

    /// # Errors
    /// Reject a missing capability or a module account as directed by the keeper.
    fn check_burn_source(&mut self, check: BurnCheck<'_>) -> Result<(), Self::Error>;

    /// # Errors
    /// Reject a malformed factory denomination or creator.
    fn check_denom(&mut self) -> Result<(), Self::Error>;

    /// Decode the recipient or source and apply application restrictions.
    ///
    /// # Errors
    /// Reject an invalid or prohibited account.
    fn account(&mut self, action: Action, owner: &str) -> Result<Self::Address, Self::Error>;

    /// Mint to the factory module and return its address.
    ///
    /// # Errors
    /// Propagate a module permission or bank error.
    fn mint(&mut self) -> Result<Self::Address, Self::Error>;

    /// # Errors
    /// Propagate a failed transfer from the module to the recipient.
    fn credit(
        &mut self,
        module: &Self::Address,
        recipient: &Self::Address,
    ) -> Result<(), Self::Error>;

    /// # Errors
    /// Propagate a failed transfer from the source to the module.
    fn debit(&mut self, source: &Self::Address) -> Result<(), Self::Error>;

    /// # Errors
    /// Propagate a failed burn from the factory's balance.
    fn burn(&mut self) -> Result<(), Self::Error>;
}

/// Execute the message server's supply change and return the address for
/// its event. An empty recipient or source defaults to the current admin.
///
/// # Errors
/// Stop at the first keeper error in the selected release's order.
pub fn execute<'a, K: Keeper>(
    version: TokenFactoryVersion,
    action: Action,
    sender: &'a str,
    account: &'a str,
    keeper: &mut K,
) -> Result<&'a str, K::Error> {
    let owner = if account.is_empty() { sender } else { account };
    if action == Action::Mint {
        keeper.check_metadata()?;
    }
    keeper.check_admin(sender)?;
    match action {
        Action::Mint => {
            keeper.check_denom()?;
            let (module, recipient) = match version {
                TokenFactoryVersion::CosmosV0_53_5 => {
                    let module = keeper.mint()?;
                    (module, keeper.account(action, owner)?)
                }
                TokenFactoryVersion::OsmosisV33_0_0 => {
                    let recipient = keeper.account(action, owner)?;
                    (keeper.mint()?, recipient)
                }
            };
            keeper.credit(&module, &recipient)?;
        }
        Action::Burn => {
            match version {
                TokenFactoryVersion::CosmosV0_53_5 => {
                    if !account.is_empty() {
                        keeper.check_burn_source(BurnCheck::RequireBurnFrom)?;
                    }
                }
                TokenFactoryVersion::OsmosisV33_0_0 => {
                    keeper.check_burn_source(BurnCheck::TextAccount(owner.as_bytes()))?;
                }
            }
            keeper.check_denom()?;
            let source = keeper.account(action, owner)?;
            keeper.debit(&source)?;
            keeper.burn()?;
        }
    }
    Ok(owner)
}
