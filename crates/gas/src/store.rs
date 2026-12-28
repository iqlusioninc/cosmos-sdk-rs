//! Ordered charges for the SDK's gas-wrapped store. Callers validate input
//! and control the store mutation. A failed charge stops the operation.

use crate::{ChargeError, Gas, GasConfig, TransactionGas, byte_cost};

/// A single call to the SDK gas meter. A zero charge still reaches the meter.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreCharge {
    /// Checked gas cost. A product outside the gas range has no value.
    pub amount: Option<Gas>,
    /// The SDK's descriptor at the point where execution can fail.
    pub descriptor: &'static str,
}

impl StoreCharge {
    const fn flat(amount: Gas, descriptor: &'static str) -> Self {
        Self {
            amount: Some(amount),
            descriptor,
        }
    }

    fn bytes(rate: Gas, len: usize, descriptor: &'static str) -> Self {
        Self {
            amount: byte_cost(rate, len),
            descriptor,
        }
    }
}

impl TransactionGas {
    /// Apply one step from a gas-wrapped store.
    ///
    /// # Errors
    ///
    /// A cost multiplication overflow fails before consuming gas. A charge
    /// that fails inside the meter follows [`Self::consume`] semantics.
    pub fn consume_store(&mut self, charge: StoreCharge) -> Result<(), ChargeError> {
        self.consume(
            charge.amount.ok_or(ChargeError::Overflow)?,
            charge.descriptor,
        )
    }
}

impl GasConfig {
    /// Charge the flat cost, perform the lookup and then charge for the
    /// key and value separately. An absent value costs zero bytes.
    ///
    /// # Errors
    ///
    /// Returns the first charge or lookup error, without doing any later work.
    pub fn read<T: AsRef<[u8]>, E>(
        &self,
        key_len: usize,
        lookup: impl FnOnce() -> Result<Option<T>, E>,
        mut charge: impl FnMut(StoreCharge) -> Result<(), E>,
    ) -> Result<Option<T>, E> {
        charge(StoreCharge::flat(self.read_cost_flat, "ReadFlat"))?;
        let value = lookup()?;
        let len = value.as_ref().map_or(0, |v| v.as_ref().len());
        charge(StoreCharge::bytes(
            self.read_cost_per_byte,
            key_len,
            "ReadPerByte",
        ))?;
        charge(StoreCharge::bytes(
            self.read_cost_per_byte,
            len,
            "ReadPerByte",
        ))?;
        Ok(value)
    }

    /// Charge for a validated key and value before setting the record.
    ///
    /// # Errors
    ///
    /// Returns on the first failed charge. The caller must skip the write.
    pub fn write<E>(
        &self,
        key_len: usize,
        value_len: usize,
        mut charge: impl FnMut(StoreCharge) -> Result<(), E>,
    ) -> Result<(), E> {
        charge(StoreCharge::flat(self.write_cost_flat, "WriteFlat"))?;
        charge(StoreCharge::bytes(
            self.write_cost_per_byte,
            key_len,
            "WritePerByte",
        ))?;
        charge(StoreCharge::bytes(
            self.write_cost_per_byte,
            value_len,
            "WritePerByte",
        ))
    }

    /// Charge before testing whether a key exists.
    pub const fn has(&self) -> StoreCharge {
        StoreCharge::flat(self.has_cost, "Has")
    }

    /// Charge before deleting a key.
    pub const fn delete(&self) -> StoreCharge {
        StoreCharge::flat(self.delete_cost, "Delete")
    }

    /// Charge at iterator creation and again before advancing. Pass the
    /// current key and value lengths, or `None` for an exhausted iterator.
    ///
    /// # Errors
    ///
    /// Returns on the first failed charge, before the iterator moves.
    pub fn seek<E>(
        &self,
        current: Option<(usize, usize)>,
        mut charge: impl FnMut(StoreCharge) -> Result<(), E>,
    ) -> Result<(), E> {
        if let Some((key_len, value_len)) = current {
            charge(StoreCharge::bytes(
                self.read_cost_per_byte,
                key_len,
                "ValuePerByte",
            ))?;
            charge(StoreCharge::bytes(
                self.read_cost_per_byte,
                value_len,
                "ValuePerByte",
            ))?;
        }
        charge(StoreCharge::flat(self.iter_next_cost_flat, "IterNextFlat"))
    }
}
