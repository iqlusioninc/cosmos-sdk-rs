//! Shared transaction and block accounting and default key/value store schedules.
//!
//! Applications charge each transaction once, using the amount their
//! transaction meter reports after capping. Transaction errors, gas floors
//! and the point at which writes are committed stay with the caller.
#![no_std]

pub mod ante;
mod cursor;
mod store;
mod transaction;
pub use cursor::{MeteredCursor, StoreEntry};
pub use store::StoreCharge;
pub use transaction::{ChargeError, TransactionGas};

/// Gas measured by the Cosmos SDK.
pub type Gas = u64;

/// Charge for the requested number of bytes, or no value on overflow.
#[must_use]
pub fn byte_cost(cost: Gas, bytes: usize) -> Option<Gas> {
    cost.checked_mul(Gas::try_from(bytes).ok()?)
}

/// Gas cost schedule for key/value stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GasConfig {
    /// Gas cost for `has`.
    pub has_cost: Gas,
    /// Gas cost for `delete`.
    pub delete_cost: Gas,
    /// Flat gas cost for `get`.
    pub read_cost_flat: Gas,
    /// Per-byte gas cost for read key/value bytes.
    pub read_cost_per_byte: Gas,
    /// Flat gas cost for `set`.
    pub write_cost_flat: Gas,
    /// Per-byte gas cost for written key/value bytes.
    pub write_cost_per_byte: Gas,
    /// Flat gas cost for each iterator seek/next step.
    pub iter_next_cost_flat: Gas,
}

impl GasConfig {
    /// Return the SDK default persistent KV gas schedule.
    #[must_use]
    pub const fn kv() -> Self {
        Self {
            has_cost: 1000,
            delete_cost: 1000,
            read_cost_flat: 1000,
            read_cost_per_byte: 3,
            write_cost_flat: 2000,
            write_cost_per_byte: 30,
            iter_next_cost_flat: 30,
        }
    }

    /// Return the SDK default transient-store gas schedule.
    #[must_use]
    pub const fn transient() -> Self {
        Self {
            has_cost: 100,
            delete_cost: 100,
            read_cost_flat: 100,
            read_cost_per_byte: 0,
            write_cost_flat: 200,
            write_cost_per_byte: 3,
            iter_next_cost_flat: 3,
        }
    }
}

/// Cumulative gas charged by transactions in one block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockGas {
    limit: Option<Gas>,
    consumed: Gas,
}

impl BlockGas {
    /// A positive consensus maximum bounds the block. A zero or negative
    /// maximum leaves it unlimited. A transaction meter uses different
    /// semantics for zero.
    #[must_use]
    pub fn new(max_gas: i64) -> Self {
        Self {
            limit: Gas::try_from(max_gas).ok().filter(|limit| *limit > 0),
            consumed: 0,
        }
    }

    /// Gas used before the next transaction or module runs.
    #[must_use]
    pub const fn consumed(&self) -> Gas {
        self.consumed
    }

    /// Whether starting another transaction is disallowed.
    #[must_use]
    pub fn is_out_of_gas(&self) -> bool {
        self.limit.is_some_and(|limit| self.consumed >= limit)
    }

    /// Charge the amount reported by the transaction meter, including for
    /// a failed transaction. Returns true if the total fits. A charge that
    /// exactly fills the block succeeds and prevents the next transaction.
    /// Both Rust applications saturate the running total on overflow.
    pub fn consume(&mut self, gas: Gas) -> bool {
        self.consumed = self.consumed.saturating_add(gas);
        self.limit.is_none_or(|limit| self.consumed <= limit)
    }
}
