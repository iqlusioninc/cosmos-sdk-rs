//! Bank supply behavior for the effective SDK module.

use core::fmt;
use cosmos_sdk_math::{Int, MathError};
use cosmos_sdk_store::bank;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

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

/// Accounting step after a module balance has been credited or debited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupplyChange {
    /// Increase the total after crediting the minter.
    Mint,
    /// Decrease the total after debiting the burner.
    Burn,
}
/// A Go panic during the supply step. The application owns recovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SupplyError {
    /// SDK integer overflow.
    Arithmetic(MathError),
    /// SDK v0.46 omits the negative coin from its error text.
    NegativeCoin(Option<String>),
}

impl fmt::Display for SupplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Arithmetic(error) => error.fmt(f),
            Self::NegativeCoin(None) => f.write_str("negative coin amount"),
            Self::NegativeCoin(Some(coin)) => write!(f, "negative coin amount: {coin}"),
        }
    }
}

impl std::error::Error for SupplyError {}

impl SupplyChange {
    /// Compute the new raw supply of a single denomination. Use zero for
    /// an absent key. Pass a validated, nonnegative coin and its unadjusted
    /// total, even when the chain has a separate supply offset.
    ///
    /// # Errors
    ///
    /// Returns the SDK panic text on overflow or a negative coin result.
    pub fn apply(
        self,
        version: SdkVersion,
        denom: &str,
        total: &Int,
        amount: &Int,
    ) -> Result<Int, SupplyError> {
        match self {
            Self::Mint => total.checked_add(amount).map_err(SupplyError::Arithmetic),
            Self::Burn => {
                let left = total.checked_sub(amount).map_err(SupplyError::Arithmetic)?;
                if left.is_negative() {
                    let include_coin = version != SdkVersion::Celestia(CelestiaSdk::V0_46);
                    return Err(SupplyError::NegativeCoin(
                        include_coin.then(|| format!("{left}{denom}")),
                    ));
                }
                Ok(left)
            }
        }
    }
}

/// Encode a bank keeper total using the original denomination bytes.
/// Zero removes the key. Supply offsets and balance indices stay untouched.
#[must_use]
pub fn supply_write(denom: &[u8], total: &Int) -> bank::Write {
    let key = bank::denom_key(bank::SUPPLY, denom);
    if total.is_zero() {
        bank::Write::Remove(key)
    } else {
        bank::Write::Set(key, total.marshal())
    }
}
