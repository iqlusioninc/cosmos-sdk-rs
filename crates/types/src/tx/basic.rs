//! Stateless checks for the Cosmos SDK transaction wrapper.

/// Maximum transaction gas accepted by the SDK.
pub const MAX_GAS_WANTED: u64 = i64::MAX as u64;

/// Classification of one decoded SDK fee coin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeeAmount {
    /// The amount was unset in the decoded coin.
    Nil,
    /// The amount was below zero.
    Negative,
    /// Zero or a positive integer.
    Nonnegative,
}

/// The portion of a decoded fee inspected by `ValidateBasic`.
pub struct Fee<'a, A> {
    /// Transaction gas limit.
    pub gas_limit: u64,
    /// Lazily classified coin amounts, in wire order.
    pub amounts: A,
    /// Explicit payer in its original spelling, or the empty string.
    pub payer: &'a str,
}

/// Failure in the SDK's transaction checks, before application fee policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BasicError<E> {
    /// `AuthInfo` has no fee.
    MissingFee,
    /// The requested gas exceeds the signed consensus range.
    InvalidGas(u64),
    /// At least one fee coin has an unset amount.
    NilAmount,
    /// At least one fee coin is negative and none are unset.
    NegativeAmount,
    /// The application's account codec rejected the explicit payer.
    InvalidPayer(E),
    /// The signatures list was empty.
    NoSignatures,
    /// The transaction wrapper has a different number of signatures and signers.
    WrongCount {
        /// Number of required signers, including the explicit payer.
        expected: usize,
        /// Number of signatures in the transaction.
        actual: usize,
    },
    /// The application could not decode an amount or resolve the signers.
    Decode(E),
}

/// Run the stateless fee, payer and signature checks on a decoded transaction.
///
/// The v0.46 SDK checks the count inside the transaction. Later releases
/// do it in the wrapper. The combined check has the same order. Supply
/// the executing SDK's signer resolution as a callback. The caller skips
/// this decorator on recheck, just as in x/auth.
///
/// # Errors
/// Returns the first error in SDK order. An amount decoding error takes
/// precedence over coin classification. An unset amount anywhere in the
/// list takes precedence over a negative amount.
pub fn validate_basic<E, A>(
    fee: Option<Fee<'_, A>>,
    signatures: usize,
    check_payer: impl FnOnce(&str) -> Result<(), E>,
    signer_count: impl FnOnce() -> Result<usize, E>,
) -> Result<(), BasicError<E>>
where
    A: IntoIterator<Item = Result<FeeAmount, E>>,
{
    let fee = fee.ok_or(BasicError::MissingFee)?;
    if fee.gas_limit > MAX_GAS_WANTED {
        return Err(BasicError::InvalidGas(fee.gas_limit));
    }
    let mut nil = false;
    let mut negative = false;
    for amount in fee.amounts {
        match amount.map_err(BasicError::Decode)? {
            FeeAmount::Nil => nil = true,
            FeeAmount::Negative => negative = true,
            FeeAmount::Nonnegative => {}
        }
    }
    if nil {
        return Err(BasicError::NilAmount);
    }
    if negative {
        return Err(BasicError::NegativeAmount);
    }
    if !fee.payer.is_empty() {
        check_payer(fee.payer).map_err(BasicError::InvalidPayer)?;
    }
    if signatures == 0 {
        return Err(BasicError::NoSignatures);
    }
    let expected = signer_count().map_err(BasicError::Decode)?;
    if signatures != expected {
        return Err(BasicError::WrongCount {
            expected,
            actual: signatures,
        });
    }
    Ok(())
}
