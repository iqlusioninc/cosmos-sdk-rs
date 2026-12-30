//! Module registrations and direct transfer policy. Each application
//! supplies the names and permissions from its own module wiring.

use super::{bech32, module};
use alloc::collections::BTreeSet;

/// The module accounts defined by an application. Permission lists keep
/// their original order because they are stored on the account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleAccounts {
    /// Module names paired with their keeper permissions.
    pub permissions: &'static [(&'static str, &'static [&'static str])],
    /// Registered modules allowed to receive external transfers.
    pub receivers: &'static [&'static str],
    /// Additional addresses to retain, including retired modules.
    pub also_blocked: &'static [&'static str],
}

impl ModuleAccounts {
    /// All current module addresses, including modules that accept bank
    /// transfers. A retired account kept in the bank block list is absent.
    #[must_use]
    pub fn registered_addresses(self) -> BTreeSet<[u8; 20]> {
        self.registered_addresses_for(|_| true)
    }

    /// Registered addresses for an application with optional modules.
    #[must_use]
    pub fn registered_addresses_for(
        self,
        mut active: impl FnMut(&str) -> bool,
    ) -> BTreeSet<[u8; 20]> {
        self.permissions
            .iter()
            .map(|&(name, _)| name)
            .filter(|name| active(name))
            .map(module)
            .collect()
    }

    /// Historical Celestia v4 to v6 bank policy. Each active address's
    /// Bech32 text becomes the name of a second module address. The bank
    /// removes the plain receiver addresses only after that conversion.
    ///
    /// # Errors
    /// Propagate an invalid Bech32 account prefix.
    pub fn blocked_encoded_addresses_for(
        self,
        prefix: &str,
        active: impl FnMut(&str) -> bool,
    ) -> Result<BTreeSet<[u8; 20]>, bech32::EncodeError> {
        let mut blocked = BTreeSet::new();
        for address in self.registered_addresses_for(active) {
            let name = bech32::convert_and_encode(prefix, &address)?;
            blocked.insert(module(&name));
        }
        for receiver in self.receivers {
            blocked.remove(&module(receiver));
        }
        blocked.extend(self.also_blocked.iter().map(|name| module(name)));
        Ok(blocked)
    }

    /// Derive the blocked module addresses for a fixed registration table.
    /// Keep the returned set for subsequent bank lookups.
    #[must_use]
    pub fn blocked_addresses(self) -> BTreeSet<[u8; 20]> {
        self.blocked_addresses_for(|_| true)
    }

    /// Include only modules active in the selected release. Retained
    /// addresses apply independently of registration and receiver status.
    /// The caller should cache results separately for each module set.
    #[must_use]
    pub fn blocked_addresses_for(self, mut active: impl FnMut(&str) -> bool) -> BTreeSet<[u8; 20]> {
        self.permissions
            .iter()
            .map(|&(name, _)| name)
            .filter(|name| active(name) && !self.receivers.contains(name))
            .chain(self.also_blocked.iter().copied())
            .map(module)
            .collect()
    }
}
