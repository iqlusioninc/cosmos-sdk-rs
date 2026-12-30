//! Module registrations and direct transfer policy. Each application
//! supplies the names and permissions from its own module wiring.

use super::module;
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
