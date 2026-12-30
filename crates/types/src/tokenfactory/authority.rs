//! Changes authorized by the current token factory administrator.
//!
//! The application checks message signers and runs `ValidateBasic` before
//! calling the message server. A denomination's creator can differ from
//! its current administrator.

use alloc::string::String;
use cosmos_sdk_version::TokenFactoryVersion;

/// First error returned by an authority operation.
#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// Only the standalone module gates metadata updates on a capability.
    Capability,
    /// The authenticated sender differs from the stored administrator.
    Unauthorized,
    /// A keeper read, validation, gas charge or write failed.
    Keeper(E),
}

/// Denomination authority on the application's current message cache.
pub trait Keeper {
    /// Error returned by the application's keeper.
    type Error;

    /// Return the current administrator, or an empty string for a proven
    /// absent authority record.
    ///
    /// # Errors
    ///
    /// Propagate missing proofs and malformed records to the caller.
    fn read_admin(&mut self, denom: &str) -> Result<String, Self::Error>;

    /// Validate the new authority metadata and store it under this denom.
    ///
    /// # Errors
    ///
    /// Propagate invalid administrator addresses and failed writes.
    fn write_admin(&mut self, denom: &str, admin: &str) -> Result<(), Self::Error>;
}

/// Bank operations required only for metadata changes.
pub trait MetadataKeeper: Keeper {
    /// The application's native bank metadata.
    type Metadata: ?Sized;

    /// Run bank metadata validation and return the base denomination.
    ///
    /// # Errors
    ///
    /// Return the first validation failure.
    fn validate<'a>(&mut self, metadata: &'a Self::Metadata) -> Result<&'a str, Self::Error>;

    /// Store the validated metadata.
    ///
    /// # Errors
    ///
    /// Propagate a failed metadata write.
    fn install(&mut self, metadata: &Self::Metadata) -> Result<(), Self::Error>;
}

/// Check authority using exact address text, including the original casing.
///
/// # Errors
///
/// Returns the lookup error or an authorization failure.
pub fn authorize<K: Keeper>(
    sender: &str,
    denom: &str,
    keeper: &mut K,
) -> Result<(), Error<K::Error>> {
    let current = keeper.read_admin(denom).map_err(Error::Keeper)?;
    if sender != current {
        return Err(Error::Unauthorized);
    }
    Ok(())
}

/// Run `ChangeAdmin` after application signer and message validation.
///
/// # Errors
///
/// Returns the first failed read, authorization check or authority write.
/// The caller discards message writes on error.
pub fn change_admin<K: Keeper>(
    version: TokenFactoryVersion,
    sender: &str,
    denom: &str,
    admin: &str,
    keeper: &mut K,
) -> Result<(), Error<K::Error>> {
    authorize(sender, denom, keeper)?;
    match version {
        TokenFactoryVersion::CosmosV0_53_5 => {}
        TokenFactoryVersion::OsmosisV33_0_0 => {
            // Osmosis setAdmin reloads the record after checking authority.
            // The second read can independently consume the remaining gas.
            keeper.read_admin(denom).map_err(Error::Keeper)?;
        }
    }
    keeper.write_admin(denom, admin).map_err(Error::Keeper)
}

/// Run `SetDenomMetadata`. The standalone module checks its capability
/// before the message server repeats bank validation.
///
/// # Errors
///
/// Returns the first failed capability, validation, authorization or bank
/// operation. The caller discards message writes on error.
pub fn set_metadata<K: MetadataKeeper>(
    version: TokenFactoryVersion,
    enabled: bool,
    sender: &str,
    metadata: &K::Metadata,
    keeper: &mut K,
) -> Result<(), Error<K::Error>> {
    match version {
        TokenFactoryVersion::CosmosV0_53_5 if !enabled => return Err(Error::Capability),
        TokenFactoryVersion::CosmosV0_53_5 | TokenFactoryVersion::OsmosisV33_0_0 => {}
    }
    let denom = keeper.validate(metadata).map_err(Error::Keeper)?;
    authorize(sender, denom, keeper)?;
    keeper.install(metadata).map_err(Error::Keeper)
}
