//! Bank query behavior for the effective SDK module.

use cosmos_sdk_math::{Int, MathError};
use cosmos_sdk_store::bank;
use cosmos_sdk_version::SdkVersion;

/// The value to decode at a bank key during a supply query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupplyField {
    /// Total minted supply. An absent key represents zero.
    Total,
    /// Signed supply adjustment, only read on the Osmosis fork.
    Offset,
}

/// Run the bank gRPC `SupplyOf` query for a validated base denomination.
///
/// The reader receives the field and its complete bank key, in keeper
/// order. Return `Ok(None)` for a proven absent value. A caller using a
/// canonical replay decoder can accept a negative offset while refusing
/// a negative total. Raw keeper reads such as the native Wasm bank query
/// use the unadjusted total directly.
///
/// # Errors
///
/// Propagates a failed read immediately. If the signed addition exceeds
/// the SDK integer range, the caller maps the arithmetic error.
pub fn supply_of<E>(
    sdk: SdkVersion,
    denom: &[u8],
    mut read: impl FnMut(SupplyField, &[u8]) -> Result<Option<Int>, E>,
    arithmetic_error: impl FnOnce(MathError) -> E,
) -> Result<Int, E> {
    let total =
        read(SupplyField::Total, &bank::denom_key(bank::SUPPLY, denom))?.unwrap_or_else(Int::zero);
    match sdk {
        SdkVersion::Celestia(_) | SdkVersion::UpstreamV0_53_9 => Ok(total),
        SdkVersion::OsmosisV0_50_14V30 => {
            let offset = read(
                SupplyField::Offset,
                &bank::denom_key(bank::SUPPLY_OFFSET, denom),
            )?
            .unwrap_or_else(Int::zero);
            let adjusted = total.checked_add(&offset).map_err(arithmetic_error)?;
            Ok(adjusted.max(Int::zero()))
        }
    }
}
