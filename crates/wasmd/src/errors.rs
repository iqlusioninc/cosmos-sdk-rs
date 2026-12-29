//! ABCI error codes and descriptions registered by both supported wasmd releases.
//! Call sites still decide which errors are deterministic and safe to expose.

use alloc::{format, string::String};

/// wasmd's default ABCI codespace.
pub const CODESPACE: &str = "wasm";

/// A contract returned an explicit execution or reply error (`ErrExecuteFailed`).
/// A host failure, including a VM trap, has a separate code.
pub const EXECUTE_FAILED: u32 = 5;

/// An event has an invalid type or attribute key (`ErrInvalidEvent`).
pub const INVALID_EVENT: u32 = 21;

/// The registered description for an x/wasm error. Codes 23 through 26
/// belonged to the retired JSON parser.
#[must_use]
pub const fn description(code: u32) -> Option<&'static str> {
    Some(match code {
        2 => "create wasm contract failed",
        3 => "contract account already exists",
        4 => "instantiate wasm contract failed",
        EXECUTE_FAILED => "execute wasm contract failed",
        6 => "insufficient gas",
        7 => "invalid genesis",
        8 => "not found",
        9 => "query wasm contract failed",
        10 => "invalid CosmosMsg from the contract",
        11 => "migrate wasm contract failed",
        12 => "empty",
        13 => "exceeds limit",
        14 => "invalid",
        15 => "duplicate",
        16 => "max transfer channels",
        17 => "unsupported for this contract",
        18 => "pinning contract failed",
        19 => "unpinning contract failed",
        20 => "unknown message from the contract",
        INVALID_EVENT => "invalid event",
        22 => "no such contract",
        27 => "max query stack size exceeded",
        28 => "no such code",
        29 => "wasmvm error",
        30 => "max call depth exceeded",
        31 => "syncing pinned codes failed",
        _ => return None,
    })
}

/// Format a registered error, wrapping it once when the keeper adds context.
#[must_use]
pub fn log(code: u32, context: &str) -> Option<String> {
    let text = description(code)?;
    Some(if context.is_empty() {
        String::from(text)
    } else {
        format!("{context}: {text}")
    })
}
