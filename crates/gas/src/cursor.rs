//! Streaming iteration with SDK store gas, independent of the source of rows.

use crate::{GasConfig, StoreCharge};

/// Full key and value lengths visible to the gas store, before stripping a
/// module prefix or decoding a legacy value.
pub trait StoreEntry {
    /// Return the key length and the value length, in bytes.
    fn lengths(&self) -> (usize, usize);
}

impl<K: AsRef<[u8]>, V: AsRef<[u8]>> StoreEntry for (K, V) {
    fn lengths(&self) -> (usize, usize) {
        (self.0.as_ref().len(), self.1.as_ref().len())
    }
}

/// A gas store iterator with at most one prefetched row. Opening charges
/// for the first row, or a flat seek for an empty range. Each advance
/// bills the current row before requesting its successor, even at the
/// last row. Looking at the current entry does not advance the iterator.
#[derive(Debug)]
pub struct MeteredCursor<T> {
    config: GasConfig,
    current: Option<T>,
}

impl<T: StoreEntry> MeteredCursor<T> {
    /// Open on the first row of a caller-provided range.
    ///
    /// # Errors
    /// Propagate the first failed seek charge.
    pub fn open<E>(
        config: GasConfig,
        first: Option<T>,
        charge: impl FnMut(StoreCharge) -> Result<(), E>,
    ) -> Result<Self, E> {
        config.seek(first.as_ref().map(StoreEntry::lengths), charge)?;
        Ok(Self {
            config,
            current: first,
        })
    }

    /// Read the current row without advancing.
    #[must_use]
    pub const fn current(&self) -> Option<&T> {
        self.current.as_ref()
    }

    /// Extract the prefetched row when consuming an iterator without
    /// further seek charges.
    #[must_use]
    pub fn into_current(self) -> Option<T> {
        self.current
    }

    /// Advance and return the previous row. An exhausted range stays
    /// exhausted without new charges or calls to the store.
    ///
    /// # Errors
    /// A charge error prevents the read. A store error propagates after
    /// the charge. Neither failure replaces the current row. As in the SDK,
    /// callers should stop iterating on either error.
    pub fn advance<E>(
        &mut self,
        charge: impl FnMut(StoreCharge) -> Result<(), E>,
        next: impl FnOnce(&T) -> Result<Option<T>, E>,
    ) -> Result<Option<T>, E> {
        let Some(current) = self.current.as_ref() else {
            return Ok(None);
        };
        self.config.seek(Some(current.lengths()), charge)?;
        let following = next(current)?;
        Ok(core::mem::replace(&mut self.current, following))
    }
}
