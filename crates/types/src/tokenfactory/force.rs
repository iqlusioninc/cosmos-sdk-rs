//! Forced transfers in the token factory keepers. A module account lookup
//! can allocate that account. The application must discard all message
//! writes on failure, including allocations made before a later rejection.

use alloc::vec::Vec;
use cosmos_sdk_version::TokenFactoryVersion;

use crate::address::ModuleAccounts;

/// The address fields of a `MsgForceTransfer`. The application keeps
/// the amount, denomination and transaction cache in its keeper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message<'a> {
    /// Administrator authorizing the transfer.
    pub sender: &'a str,
    /// Account to debit.
    pub from: &'a str,
    /// Account to credit.
    pub to: &'a str,
}

/// Address error returned by the message's basic checks.
#[derive(Debug, PartialEq, Eq)]
pub struct AddressError<E> {
    /// Keeper prefix to put before the address codec's diagnostic.
    pub context: &'static str,
    /// The application's original address error.
    pub source: E,
}

/// First failure in the keeper. Applications map these to their native
/// errors and distinguish keeper rejection from missing replay evidence.
#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// The standalone keeper requires its force transfer capability.
    Capability,
    /// The account keeper returned no account for a registered name.
    MissingModule(&'static str),
    /// A module cannot be debited.
    ModuleSender,
    /// Osmosis disallows every registered module as a recipient.
    ModuleRecipient,
    /// The standalone keeper checks the bank's blocked address set.
    Blocked,
    /// Authority, codec, module lookup or bank error.
    Keeper(E),
}

type Registration = (&'static str, &'static [&'static str]);

/// The keeper reads all registered module accounts in name order.
/// Cache this list separately for each application registration table.
#[derive(Debug)]
pub struct Modules(Vec<Registration>);

impl Modules {
    /// Sort by module name without changing permission order. Include
    /// registered bank receivers and omit retired bank-only entries.
    #[must_use]
    pub fn new(accounts: ModuleAccounts) -> Self {
        let mut entries = accounts.permissions.to_vec();
        entries.sort_unstable_by_key(|&(name, _)| name);
        Self(entries)
    }
}

/// Application operations on the current message cache.
pub trait Keeper {
    /// Application-specific error.
    type Error;
    /// Decoded user or contract address.
    type Address: AsRef<[u8]>;
    /// Address returned by the account keeper.
    type ModuleAddress: AsRef<[u8]>;

    /// Read the current administrator and require the exact sender.
    ///
    /// # Errors
    /// Propagate read and authorization failures.
    fn check_admin(&mut self, sender: &str) -> Result<(), Self::Error>;

    /// Deconstruct the denomination as a token factory denomination.
    ///
    /// # Errors
    /// Propagate an invalid denomination or creator.
    fn check_denom(&mut self) -> Result<(), Self::Error>;

    /// Decode an endpoint using the application's account codec.
    ///
    /// # Errors
    /// Propagate an invalid address.
    fn account(&mut self, address: &str) -> Result<Self::Address, Self::Error>;

    /// Load the registered module account, creating it if the SDK would.
    ///
    /// # Errors
    /// Propagate failed reads or allocations. Only return `None` when the
    /// keeper has established that the account is unavailable.
    fn module(
        &mut self,
        name: &'static str,
        permissions: &[&str],
    ) -> Result<Option<Self::ModuleAddress>, Self::Error>;

    /// Ask the bank whether this recipient is blocked.
    fn blocked(&mut self, to: &Self::Address) -> bool;

    /// Send the message amount between the two decoded accounts.
    ///
    /// # Errors
    /// Propagate the first bank error.
    fn send(&mut self, from: &Self::Address, to: &Self::Address) -> Result<(), Self::Error>;
}

impl<'a> Message<'a> {
    /// Type of the event after a successful bank send.
    pub const EVENT_TYPE: &'static str = "force_transfer";

    /// Emit these fields in order after the bank succeeds. The coin is the
    /// SDK amount followed by the denomination. Preserve endpoint spelling.
    #[must_use]
    pub const fn attributes(self, coin: &'a str) -> [(&'static str, &'a str); 3] {
        [
            ("transfer_from_address", self.from),
            ("transfer_to_address", self.to),
            ("amount", coin),
        ]
    }

    /// Validate the sender and both endpoints before the app checks the
    /// coin. This also runs for a message whose capability is disabled.
    ///
    /// # Errors
    /// Report the first failed field using the selected module's label.
    pub fn validate_addresses<E>(
        self,
        version: TokenFactoryVersion,
        mut check: impl FnMut(&'a str) -> Result<(), E>,
    ) -> Result<(), AddressError<E>> {
        let (from, to) = match version {
            TokenFactoryVersion::CosmosV0_53_5 => ("Invalid from address", "Invalid to address"),
            TokenFactoryVersion::OsmosisV33_0_0 => ("Invalid address", "Invalid address"),
        };
        for (field, context) in [
            (self.sender, "Invalid sender address"),
            (self.from, from),
            (self.to, to),
        ] {
            check(field).map_err(|source| AddressError { context, source })?;
        }
        Ok(())
    }

    /// Run the message server after basic validation. Only the standalone
    /// keeper checks the application's `enabled` capability.
    ///
    /// # Errors
    /// Stop at the first failure in the selected version's call order.
    pub fn execute<K: Keeper>(
        self,
        version: TokenFactoryVersion,
        enabled: bool,
        modules: &Modules,
        keeper: &mut K,
    ) -> Result<(), Error<K::Error>> {
        if version == TokenFactoryVersion::CosmosV0_53_5 && !enabled {
            return Err(Error::Capability);
        }
        keeper.check_admin(self.sender).map_err(Error::Keeper)?;
        keeper.check_denom().map_err(Error::Keeper)?;
        let from = keeper.account(self.from).map_err(Error::Keeper)?;
        let destination = match version {
            TokenFactoryVersion::OsmosisV33_0_0 => {
                Some(keeper.account(self.to).map_err(Error::Keeper)?)
            }
            TokenFactoryVersion::CosmosV0_53_5 => None,
        };
        for &(name, permissions) in &modules.0 {
            let account = keeper
                .module(name, permissions)
                .map_err(Error::Keeper)?
                .ok_or(Error::MissingModule(name))?;
            if account.as_ref() == from.as_ref() {
                return Err(Error::ModuleSender);
            }
            if destination
                .as_ref()
                .is_some_and(|to| account.as_ref() == to.as_ref())
            {
                return Err(Error::ModuleRecipient);
            }
        }
        let to = if let Some(to) = destination {
            to
        } else {
            let to = keeper.account(self.to).map_err(Error::Keeper)?;
            if keeper.blocked(&to) {
                return Err(Error::Blocked);
            }
            to
        };
        keeper.send(&from, &to).map_err(Error::Keeper)
    }
}
