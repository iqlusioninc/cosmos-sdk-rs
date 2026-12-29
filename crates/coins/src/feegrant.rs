//! Fee grant checks shared by the legacy SDK and standalone feegrant modules.

mod acceptance;

pub use acceptance::{Basic, Decision, Limit, Periodic};
use std::collections::HashSet;

/// SDK gas charged per entry in each list, including repeated names.
pub const MSG_CHECK_GAS: u64 = 10;

/// Check an allowed-message grant against the transaction's type URLs.
///
/// The keeper meters every configured entry, then each message through
/// the first refusal. Membership uses borrowed strings and does not depend
/// on the order in which a hash set would enumerate them.
///
/// # Errors
/// Propagates the first gas meter error before comparing that entry.
pub fn all_message_types_allowed<'a, 'b, E>(
    allowed: impl IntoIterator<Item = &'a str>,
    messages: impl IntoIterator<Item = &'b str>,
    mut charge: impl FnMut(u64, &'static str) -> Result<(), E>,
) -> Result<bool, E> {
    let mut types = HashSet::new();
    for name in allowed {
        charge(MSG_CHECK_GAS, "check msg")?;
        types.insert(name);
    }
    for message in messages {
        charge(MSG_CHECK_GAS, "check msg")?;
        if !types.contains(message) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether every denomination in a periodic limit occurs in the basic limit.
///
/// Pass the two validated lists in strictly increasing order. The SDK first
/// validates positive coin amounts. A nil basic limit is unrestricted.
/// Each basic denomination is visited at most once.
pub fn period_denoms_covered<'a, 'b>(
    basic: Option<impl Iterator<Item = &'a str>>,
    period: impl IntoIterator<Item = &'b str>,
) -> bool {
    let Some(mut remaining) = basic else {
        return true;
    };
    period
        .into_iter()
        .all(|denom| remaining.any(|candidate| candidate == denom))
}
