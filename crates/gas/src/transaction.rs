//! Transaction-level charging. Store errors, panic recovery and optional
//! tracing remain in the application.

use super::Gas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Limit {
    Finite(Gas),
    Infinite,
    InfiniteSaturating,
}

/// Failure from one gas charge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeError {
    /// Addition overflowed before the limit check.
    Overflow,
    /// A representable sum exceeded the configured limit.
    OutOfGas {
        /// Transaction limit.
        limit: Gas,
        /// Uncapped consumption after this charge.
        consumed: Gas,
        /// True exactly once, at the charge where Go would start unwinding.
        first: bool,
    },
}

/// SDK transaction gas. A finite zero limit disallows every positive charge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionGas {
    limit: Limit,
    consumed: Gas,
    first_out_of_gas: Option<(&'static str, Gas)>,
}

impl TransactionGas {
    const fn empty(limit: Limit) -> Self {
        Self {
            limit,
            consumed: 0,
            first_out_of_gas: None,
        }
    }

    /// Start a finite meter.
    #[must_use]
    pub const fn new(limit: Gas) -> Self {
        Self::empty(Limit::Finite(limit))
    }

    /// Start a Go infinite meter. On arithmetic overflow Go stores zero
    /// before raising its overflow error.
    #[must_use]
    pub const fn infinite() -> Self {
        Self::empty(Limit::Infinite)
    }

    /// Preserve the Rust store adapter's historical saturation on overflow.
    /// The charge still returns an error.
    #[must_use]
    pub const fn infinite_saturating() -> Self {
        Self::empty(Limit::InfiniteSaturating)
    }

    /// Finite gas limit, if any.
    #[must_use]
    pub const fn limit(&self) -> Option<Gas> {
        match self.limit {
            Limit::Finite(value) => Some(value),
            Limit::Infinite | Limit::InfiniteSaturating => None,
        }
    }

    /// Total charged, including an over-limit charge.
    #[must_use]
    pub const fn consumed(&self) -> Gas {
        self.consumed
    }

    /// Consumption capped at the transaction limit for block accounting.
    #[must_use]
    pub fn consumed_to_limit(&self) -> Gas {
        self.limit()
            .map_or(self.consumed, |limit| limit.min(self.consumed))
    }

    /// Unspent gas, or None for an unlimited transaction.
    #[must_use]
    pub fn remaining(&self) -> Option<Gas> {
        self.limit()
            .map(|limit| limit.saturating_sub(self.consumed))
    }

    /// Go's `IsPastLimit` is strict.
    #[must_use]
    pub fn is_past_limit(&self) -> bool {
        self.limit().is_some_and(|limit| self.consumed > limit)
    }

    /// Go's `IsOutOfGas` includes the exact limit.
    #[must_use]
    pub fn is_out_of_gas(&self) -> bool {
        self.limit().is_some_and(|limit| self.consumed >= limit)
    }

    /// Descriptor and uncapped total at the first over-limit charge,
    /// replaced only by [`Self::charge_on_unwind`] or [`Self::consume_deferred`].
    #[must_use]
    pub const fn first_out_of_gas(&self) -> Option<(&'static str, Gas)> {
        self.first_out_of_gas
    }

    /// Discard later charges when recovering at the recorded gas failure.
    pub fn rewind_to_first_out_of_gas(&mut self) {
        if let Some((_, consumed)) = self.first_out_of_gas {
            self.consumed = consumed;
        }
    }

    /// Apply a deferred charge while recovering an out-of-gas panic.
    ///
    /// A Go defer runs against the meter at the panic. A new panic replaces
    /// that recovery point. Preserve any higher usage accumulated by callers
    /// that handled the earlier error until the explicit rewind. This path
    /// saturates like Celestia's deferred IBC verification charge.
    ///
    /// Returns the new recovery total, or `None` without changing the meter
    /// when no out-of-gas failure is pending.
    #[must_use]
    pub fn charge_on_unwind(&mut self, amount: Gas, descriptor: &'static str) -> Option<Gas> {
        let (_, at_panic) = self.first_out_of_gas?;
        let consumed = at_panic.saturating_add(amount);
        self.first_out_of_gas = Some((descriptor, consumed));
        self.consumed = self.consumed.max(consumed);
        Some(consumed)
    }

    /// Charge a Go defer at its recovery point. A second limit failure
    /// replaces the first one's descriptor and total. This also works
    /// when the original panic happened on a different meter.
    ///
    /// # Errors
    ///
    /// Reports arithmetic overflow and exhausted gas as [`Self::consume`]
    /// does. Only the first failure starts a new unwind.
    pub fn consume_deferred(
        &mut self,
        amount: Gas,
        descriptor: &'static str,
    ) -> Result<(), ChargeError> {
        self.rewind_to_first_out_of_gas();
        let result = self.consume(amount, descriptor);
        if let Err(ChargeError::OutOfGas { consumed, .. }) = result {
            self.first_out_of_gas = Some((descriptor, consumed));
        }
        result
    }

    /// Apply a charge and retain the first failure for recovery.
    ///
    /// # Errors
    ///
    /// Returns overflow before testing the limit. A charge that reaches
    /// the limit exactly succeeds, even if it uses the last unit.
    pub fn consume(&mut self, amount: Gas, descriptor: &'static str) -> Result<(), ChargeError> {
        let Some(next) = self.consumed.checked_add(amount) else {
            self.consumed = match self.limit {
                Limit::Infinite => 0,
                Limit::Finite(_) | Limit::InfiniteSaturating => Gas::MAX,
            };
            return Err(ChargeError::Overflow);
        };
        self.consumed = next;
        if let Some(limit) = self.limit()
            && next > limit
        {
            let first = self.first_out_of_gas.is_none();
            self.first_out_of_gas.get_or_insert((descriptor, next));
            return Err(ChargeError::OutOfGas {
                limit,
                consumed: next,
                first,
            });
        }
        Ok(())
    }
}
