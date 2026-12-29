//! Delegator starting information stored by the distribution keeper.
use cosmos_sdk_math::{LegacyDec, Result};
use prost::Message;

use crate::staking::ExchangeRate;

/// The reward baseline recorded by `AfterDelegationModified`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartingInfo {
    /// The validator's most recently closed reward period.
    pub previous_period: u64,
    /// Delegated tokens at that point, truncated at SDK decimal precision.
    pub stake: LegacyDec,
    /// Block height converted with Go's unsigned cast.
    pub height: u64,
}

#[derive(Message)]
struct DelegatorStartingInfo {
    #[prost(uint64, tag = "1")]
    previous_period: u64,
    #[prost(string, tag = "2")]
    stake: String,
    #[prost(uint64, tag = "3")]
    height: u64,
}

impl StartingInfo {
    /// Calculate the starting stake using the validator's new exchange rate.
    /// Retain the previous period before reading the validator and delegation.
    /// An ordinary reward query rounds this conversion. The stored baseline
    /// uses the keeper's truncated quotient.
    ///
    /// # Errors
    /// Return the SDK arithmetic error if the rate cannot be applied.
    pub fn from_shares(
        previous_period: u64,
        height: u64,
        rate: ExchangeRate<'_>,
        shares: &LegacyDec,
    ) -> Result<Self> {
        Ok(Self {
            previous_period,
            stake: rate.tokens_from_shares_truncated(shares)?,
            height,
        })
    }

    /// Encode the keeper's protobuf value with the scaled decimal stake.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        DelegatorStartingInfo {
            previous_period: self.previous_period,
            stake: self.stake.as_scaled().to_string(),
            height: self.height,
        }
        .encode_to_vec()
    }
}
