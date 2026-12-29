//! Convert between the SDK transaction meter and wasmvm. The node
//! separately enforces any local execution and compilation limits.

use crate::{GAS_MULTIPLIER, Version};

/// Descriptor for gas consumed by the VM, including a charge past the limit.
pub const CONTRACT: &str = "wasm contract";
/// The keeper also stops when the VM consumes the last unit exactly.
pub const AT_LIMIT: &str = "Wasm engine function execution";

/// Go panic classification and descriptor from the selected gas register.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LimitError {
    /// The v0.54 keeper reports an exhausted gas meter.
    OutOfGas(&'static str),
    /// The v0.60 keeper reports an arithmetic overflow.
    GasOverflow(&'static str),
}

/// VM gas available to the next invocation, matching `runtimeGasForContract`.
/// Pass the original finite SDK limit and total consumption. An infinite
/// meter has no limit, while a finite meter can itself have limit `u64::MAX`.
///
/// # Errors
///
/// Returns the selected keeper's error when its uint64 gas conversion
/// produces a result smaller than the remaining SDK gas.
pub const fn budget(
    version: Version,
    limit: Option<u64>,
    consumed: u64,
) -> Result<u64, LimitError> {
    let Some(limit) = limit else {
        return Ok(u64::MAX);
    };
    if consumed >= limit {
        return Ok(0);
    }
    if limit == u64::MAX {
        return Ok(u64::MAX);
    }
    let remaining = limit - consumed;
    // Both Go releases compare the wrapped uint64 product with the
    // source. Checked or saturating multiplication changes that result.
    let vm_gas = remaining.wrapping_mul(GAS_MULTIPLIER);
    if vm_gas < remaining {
        return Err(match version {
            Version::V0_54_12 => LimitError::OutOfGas("overflow"),
            Version::V0_60_11 => LimitError::GasOverflow("ToWasmVMGas"),
        });
    }
    Ok(vm_gas)
}

/// Keeper settlement after the VM has returned control to the application.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Charge {
    /// Consume this many SDK units with the descriptor [`CONTRACT`].
    pub sdk_gas: u64,
    /// If the charge succeeds and this is true, stop with [`AT_LIMIT`]
    /// without consuming another SDK unit.
    pub at_limit: bool,
}

/// Settle VM gas after any host callbacks have charged the SDK meter.
/// Partial SDK units are truncated, including immediately below the limit.
#[must_use]
pub const fn charge(vm_gas: u64, remaining: Option<u64>) -> Charge {
    let sdk_gas = vm_gas / GAS_MULTIPLIER;
    Charge {
        sdk_gas,
        at_limit: matches!(remaining, Some(left) if left == sdk_gas),
    }
}

/// Run a contract query on a fresh SDK meter and settle it on its parent.
/// Both keeper versions truncate the VM allowance to whole SDK units.
///
/// The adapter installs the supplied child limit, discards cached writes
/// and events, and restores the parent before returning its outcome and
/// **uncapped** child consumption. Return plugin errors and recovered
/// panics as values in `T` so the parent pays on those paths too.
///
/// # Errors
///
/// Returns the parent charge error in preference to the plugin outcome,
/// matching the deferred charge in Go's query handler.
pub fn subquery<C: ?Sized, T, E>(
    context: &mut C,
    vm_limit: u64,
    run: impl FnOnce(&mut C, u64) -> (T, u64),
    charge_parent: impl FnOnce(&mut C, u64, &'static str) -> Result<(), E>,
) -> Result<T, E> {
    let (outcome, consumed) = run(context, vm_limit / GAS_MULTIPLIER);
    charge_parent(context, consumed, "contract sub-query")?;
    Ok(outcome)
}

/// Internal VM gas after charging for the raw result bytes, before
/// parsing JSON. An invalid response still pays for its bytes.
///
/// Both keepers charge one SDK unit per byte. The Go binding compares
/// only internal usage plus deserialization with the original VM limit.
/// If this returns `None`, fail the call and keep the old internal usage.
/// External host calls have already charged the SDK meter.
#[must_use]
pub const fn response_gas(vm_limit: u64, internal: u64, result_bytes: u64) -> Option<u64> {
    // wasmvm uses uint64 for both the fraction numerator and the sum.
    let total = internal.wrapping_add(GAS_MULTIPLIER.wrapping_mul(result_bytes));
    if total > vm_limit { None } else { Some(total) }
}
