//! The wasmd staking query response. The application supplies the
//! delegations in SDK store order and looks up each validator on demand.
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use serde::Serialize;

use crate::AddressApi;

/// One SDK delegation, before looking up the validator's exchange rate.
#[derive(Debug, Clone)]
pub struct Delegation<T> {
    /// Stored account address.
    pub delegator: String,
    /// Stored validator operator address.
    pub validator: String,
    /// The application's representation of the delegation shares.
    pub shares: T,
}

/// Errors in the order the Wasm keeper encounters them.
#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// Failed to parse the stored delegator address.
    Delegator(String),
    /// Failed to parse the stored validator operator address.
    Validator(String),
    /// The validator lookup or share conversion failed.
    Lookup(E),
}

/// Serialize in the field order of wasmvm's `AllDelegationsResponse`.
/// An empty result contains an empty array.
#[derive(Debug, Serialize)]
pub struct AllDelegations<'a> {
    delegations: Vec<Position<'a>>,
}

#[derive(Debug, Serialize)]
struct Position<'a> {
    delegator: String,
    validator: String,
    amount: Coin<'a>,
}

#[derive(Debug, Serialize)]
struct Coin<'a> {
    denom: &'a str,
    amount: String,
}

/// Convert the results of the SDK delegator scan to a wasmd response.
/// Callers read the bond denomination after the scan, even when empty.
/// The callback receives the raw operator address and returns the token
/// amount after rounding to a decimal and truncating to an integer.
///
/// Each row incurs its own lookup, including repeated validators. The
/// caller meters or bounds the scan and supplies the application verifier.
///
/// # Errors
/// Returns the first address or keeper error without reading later validators.
pub fn all_delegations<'a, T, A: ToString, E>(
    accounts: AddressApi<'_>,
    denom: &'a str,
    rows: impl IntoIterator<Item = Delegation<T>>,
    mut tokens: impl FnMut(&[u8], T) -> Result<A, E>,
) -> Result<AllDelegations<'a>, Error<E>> {
    let prefix = format!("{}valoper", accounts.prefix);
    let validators = AddressApi {
        prefix: &prefix,
        ..accounts
    };
    let mut delegations = Vec::new();
    for row in rows {
        let owner = accounts
            .decode(row.delegator.as_bytes())
            .map_err(Error::Delegator)?;
        let operator = validators
            .decode(row.validator.as_bytes())
            .map_err(Error::Validator)?;
        let amount = tokens(&operator, row.shares).map_err(Error::Lookup)?;
        delegations.push(Position {
            delegator: accounts.encode(&owner).map_err(Error::Delegator)?,
            validator: validators.encode(&operator).map_err(Error::Validator)?,
            amount: Coin {
                denom,
                amount: amount.to_string(),
            },
        });
    }
    Ok(AllDelegations { delegations })
}
