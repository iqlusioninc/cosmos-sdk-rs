//! Versioned x/evidence decisions for ABCI duplicate votes and light client
//! attacks. The application binds a keeper to one consensus address and
//! supplies a transaction or block cache for all writes.

use alloc::vec::Vec;
use cosmos_sdk_types::time::saturating_sub;
use cosmos_sdk_version::EvidenceVersion;
use prost::Message;
use sha2::{Digest, Sha256};

/// SDK double-sign jail deadline, 9999-12-31T23:59:59Z.
pub const DOUBLE_SIGN_JAIL_END_UNIX: i64 = 253_402_300_799;
/// A validator update becomes effective one block after the next header.
pub const VALIDATOR_UPDATE_DELAY: i64 = 1;

/// Only the two `CometBFT` misbehavior variants handled by x/evidence.
#[must_use]
pub const fn recognized(kind: i32) -> bool {
    matches!(kind, 1 | 2)
}

/// Consensus evidence age limits. Equality is allowed on either axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaxAge {
    /// Block difference from the infraction.
    pub blocks: i64,
    /// Go duration in nanoseconds.
    pub nanos: i64,
}

/// Facts from the validator before applying penalties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Validator {
    /// The validator has a nonempty operator address.
    pub has_operator: bool,
    /// True only for an unbonded validator. Unbonding remains slashable.
    pub unbonded: bool,
    /// Previously jailed validators need no second call to Jail.
    pub jailed: bool,
}

/// Misbehavior supplied by the consensus engine. The adapter owns the
/// consensus address and the original record used for persistence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Equivocation {
    /// ABCI `MisbehaviorType`.
    pub kind: i32,
    /// Height of the infraction.
    pub height: i64,
    /// Infraction time as Unix seconds and nanoseconds.
    pub time: (i64, i32),
    /// Voting power when the infraction occurred.
    pub power: i64,
}

/// Errors the application translates into its SDK or replay error model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// The staking keeper returned `ErrNoValidatorFound` on an upstream SDK.
    MissingValidator,
    /// Go stops execution if an eligible validator has no signing record.
    MissingSigningInfo,
    /// An application keeper failed. Discard the affected cache.
    Keeper(E),
}

/// Ordered accesses for one validator. An unavailable proof or a store
/// failure is an error even when a proven absence would skip the infraction.
pub trait Keeper {
    /// Application-specific keeper or proof error.
    type Error;

    /// Look up the validator by consensus address. Return None for the
    /// staking keeper's missing-validator result.
    ///
    /// # Errors
    /// Return a lookup error if the index or validator cannot be read.
    fn validator(&mut self) -> Result<Option<Validator>, Self::Error>;
    /// Whether the slashing keeper knows this public key.
    ///
    /// # Errors
    /// Return an error when key presence cannot be established.
    fn has_pubkey(&mut self) -> Result<bool, Self::Error>;
    /// Check for a signing record before the tombstone lookup.
    ///
    /// # Errors
    /// Return an error for an unavailable signing record proof.
    fn has_signing_info(&mut self) -> Result<bool, Self::Error>;
    /// Whether the validator has already received a permanent penalty.
    ///
    /// # Errors
    /// Return an error if the signing record cannot be decoded.
    fn is_tombstoned(&mut self) -> Result<bool, Self::Error>;
    /// Read the double-sign fraction and apply staking and distribution hooks.
    ///
    /// # Errors
    /// Propagate missing parameters and failed stake adjustments.
    fn slash(&mut self, power: i64, distribution_height: i64) -> Result<(), Self::Error>;
    /// Remove the validator from the power index.
    ///
    /// # Errors
    /// Propagate errors updating the validator and its power index.
    fn jail(&mut self) -> Result<(), Self::Error>;
    /// Set the signing record's jail deadline, with zero nanoseconds.
    ///
    /// # Errors
    /// Propagate errors updating the signing deadline.
    fn jail_until(&mut self, seconds: i64) -> Result<(), Self::Error>;
    /// Mark the signing record as permanently jailed.
    ///
    /// # Errors
    /// Propagate errors recording the permanent ban.
    fn tombstone(&mut self) -> Result<(), Self::Error>;
    /// Save the original equivocation after all penalties succeed.
    ///
    /// # Errors
    /// Propagate encoding and evidence store errors.
    fn persist(&mut self) -> Result<(), Self::Error>;
}

impl Equivocation {
    fn expired(self, height: i64, now: (i64, i32), limit: Option<MaxAge>) -> bool {
        limit.is_some_and(|age| {
            height.wrapping_sub(self.height) > age.blocks
                && saturating_sub(now, self.time) > age.nanos
        })
    }

    /// Apply the pinned keeper's eligibility checks, then slash, jail,
    /// tombstone and record the infraction. Ignored evidence returns success.
    ///
    /// # Errors
    /// Propagate keeper failures, required missing validators and missing signing info.
    pub fn handle<K: Keeper>(
        self,
        version: EvidenceVersion,
        keeper: &mut K,
        height: i64,
        now: (i64, i32),
        limit: Option<MaxAge>,
    ) -> Result<(), Error<K::Error>> {
        if !recognized(self.kind) {
            return Ok(());
        }
        // The embedded keeper checks both the key and expiry before it
        // asks staking. The separate module queries staking first.
        let legacy = version == EvidenceVersion::EmbeddedV0_46;
        if legacy
            && (!keeper.has_pubkey().map_err(Error::Keeper)? || self.expired(height, now, limit))
        {
            return Ok(());
        }
        let Some(validator) = keeper.validator().map_err(Error::Keeper)? else {
            return match version {
                EvidenceVersion::EmbeddedV0_46 | EvidenceVersion::CelestiaV0_1_2 => Ok(()),
                EvidenceVersion::UpstreamV0_1_1 | EvidenceVersion::UpstreamV0_2_0 => {
                    Err(Error::MissingValidator)
                }
            };
        };
        if validator.unbonded {
            return Ok(());
        }
        if !legacy {
            if validator.has_operator && !keeper.has_pubkey().map_err(Error::Keeper)? {
                return Ok(());
            }
            if self.expired(height, now, limit) {
                return Ok(());
            }
        }
        if !keeper.has_signing_info().map_err(Error::Keeper)? {
            return Err(Error::MissingSigningInfo);
        }
        if keeper.is_tombstoned().map_err(Error::Keeper)? {
            return Ok(());
        }
        keeper
            .slash(self.power, self.height.wrapping_sub(VALIDATOR_UPDATE_DELAY))
            .map_err(Error::Keeper)?;
        if !validator.jailed {
            keeper.jail().map_err(Error::Keeper)?;
        }
        keeper
            .jail_until(DOUBLE_SIGN_JAIL_END_UNIX)
            .map_err(Error::Keeper)?;
        keeper.tombstone().map_err(Error::Keeper)?;
        keeper.persist().map_err(Error::Keeper)
    }
}

/// Encode the evidence store entry. Supply the canonical gogoproto
/// Equivocation bytes, including the non-nullable timestamp. Its digest
/// identifies the key, while the value uses the SDK's Any envelope.
#[must_use]
pub fn record(encoded: Vec<u8>) -> ([u8; 33], Vec<u8>) {
    let mut key = [0; 33];
    key[1..].copy_from_slice(&Sha256::digest(&encoded));
    let value = prost_types::Any {
        type_url: "/cosmos.evidence.v1beta1.Equivocation".into(),
        value: encoded,
    };
    (key, value.encode_to_vec())
}
