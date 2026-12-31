//! What a node does with blocks, as `CometBFT` v0.38.27 does it (`state/`, `store/`
//! and the handshake of `consensus/replay.go`).
//!
//! An [`Executor`] makes blocks to propose, checks those of others, stores them
//! and has the [`Application`] execute them. It implements
//! [`Blocks`](cosmos_sdk_comet_consensus::Blocks), so that a
//! [`Runner`](cosmos_sdk_comet_consensus::Runner) can agree on them with other validators.
//! Each chain provides its own ABCI application and transaction checks.
//!
//! The stores and evidence pool come from celestia-rs. This crate implements
//! upstream `CometBFT` rules for vote timestamps, commit sizes and block limits.
//!
//! The mempool is one's own [`Transactions`], and there are no events for subscribers.

mod executor;
mod rules;
mod stores;

pub use executor::{
    Application, BlockContext, CheckTx, Config, Executor, OpenError, Queries, Transactions,
};
pub use nodestore::State;
pub use rules::{Invalid, after_snapshot, at_genesis, tx_limits, validate};
pub use stores::Stores;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod network_tests;
