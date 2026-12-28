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
    amount: Coin<&'a str>,
}

/// A wasmvm coin with an integer amount. Lists can borrow the bond
/// denomination for every row. A single result owns its strings.
#[derive(Debug, Serialize)]
pub struct Coin<D = String> {
    /// Bank denomination.
    pub denom: D,
    /// Base ten integer, including zero for a truncated reward.
    pub amount: String,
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

/// Chain reads used by the wasmd single-delegation query. The application
/// meters the reads and supplies its staking arithmetic and distribution
/// keeper. Amounts are integer strings as required by wasmvm.
pub trait DelegationKeeper {
    /// Shares stored with one delegation.
    type Shares;
    /// The application validator or its exchange rate.
    type Validator;
    /// Application errors, including proof failures and gas exhaustion.
    type Error;

    /// Read the primary record. Return `None` only for proven absence.
    ///
    /// # Errors
    /// Propagate all other store and decode failures.
    fn get_delegation(
        &mut self,
        owner: &[u8],
        operator: &[u8],
    ) -> Result<Option<Delegation<Self::Shares>>, Self::Error>;

    /// Read the validator by operator address.
    ///
    /// # Errors
    /// An absent validator for an existing delegation is an error.
    fn validator(&mut self, operator: &[u8]) -> Result<Self::Validator, Self::Error>;

    /// Read the staking bond denomination.
    ///
    /// # Errors
    /// Propagate errors loading staking parameters.
    fn bond_denom(&mut self) -> Result<String, Self::Error>;

    /// Round tokens from shares before truncating to an integer.
    ///
    /// # Errors
    /// Propagate errors computing the exchange rate or converting shares.
    fn tokens(validator: &Self::Validator, shares: &Self::Shares) -> Result<String, Self::Error>;

    /// Check the receiving redelegation index for this account and validator.
    ///
    /// # Errors
    /// Propagate errors opening or reading the index.
    fn receiving(&mut self, owner: &[u8], operator: &[u8]) -> Result<bool, Self::Error>;

    /// Calculate accumulated rewards on a discarded state branch. Truncate
    /// each amount to an integer and retain coins that truncate to zero.
    ///
    /// # Errors
    /// Propagate errors from the distribution keeper.
    fn rewards(
        &mut self,
        owner: &[u8],
        operator: &[u8],
        validator: &Self::Validator,
        shares: &Self::Shares,
    ) -> Result<Vec<Coin>, Self::Error>;
}

/// An absent delegation serializes to the empty object.
#[derive(Debug, Serialize)]
pub struct DelegationResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    delegation: Option<FullDelegation>,
}

#[derive(Debug, Serialize)]
struct FullDelegation {
    delegator: String,
    validator: String,
    amount: Coin,
    accumulated_rewards: Vec<Coin>,
    can_redelegate: Coin,
}

/// Run the wasmd staking query in keeper order using decoded request
/// addresses. Like Go, subsequent reads use the stored addresses and
/// any receiving redelegation blocks redelegating the whole balance.
///
/// # Errors
/// Return the first malformed stored address or keeper error.
pub fn delegation<K: DelegationKeeper>(
    accounts: AddressApi<'_>,
    owner: &[u8],
    operator: &[u8],
    keeper: &mut K,
) -> Result<DelegationResponse, Error<K::Error>> {
    let Some(row) = keeper
        .get_delegation(owner, operator)
        .map_err(Error::Lookup)?
    else {
        return Ok(DelegationResponse { delegation: None });
    };
    let prefix = format!("{}valoper", accounts.prefix);
    let validators = AddressApi {
        prefix: &prefix,
        ..accounts
    };
    let owner = accounts
        .decode(row.delegator.as_bytes())
        .map_err(Error::Delegator)?;
    let op = validators
        .decode(row.validator.as_bytes())
        .map_err(Error::Validator)?;
    let validator = keeper.validator(&op).map_err(Error::Lookup)?;
    let denom = keeper.bond_denom().map_err(Error::Lookup)?;
    let amount = K::tokens(&validator, &row.shares).map_err(Error::Lookup)?;
    let receiving = keeper.receiving(&owner, &op).map_err(Error::Lookup)?;
    let accumulated_rewards = keeper
        .rewards(&owner, &op, &validator, &row.shares)
        .map_err(Error::Lookup)?;
    let available = if receiving {
        String::from("0")
    } else {
        amount.clone()
    };
    Ok(DelegationResponse {
        delegation: Some(FullDelegation {
            delegator: accounts.encode(&owner).map_err(Error::Delegator)?,
            validator: validators.encode(&op).map_err(Error::Validator)?,
            amount: Coin {
                denom: denom.clone(),
                amount,
            },
            accumulated_rewards,
            can_redelegate: Coin {
                denom,
                amount: available,
            },
        }),
    })
}
