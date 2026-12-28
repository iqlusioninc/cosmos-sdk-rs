//! Wasmd bank responses in `wasmvm` field order with Go string escaping.
//! Applications supply bank rows in keeper order. No sorting or amount
//! parsing occurs here.

use alloc::vec::Vec;
use core::fmt;
use cosmos_sdk_json::{encode_string, encoded_string_len};

const OBJECT: &[u8] = br#"{"amount":"#;
const LIST: &[u8] = br#"{"amount":["#;
const END: &[u8] = b"]}";
const DENOM: &[u8] = br#"{"denom":"#;
const VALUE: &[u8] = br#","amount":"#;

fn coin(out: &mut Vec<u8>, denom: &[u8], amount: &str) {
    out.extend_from_slice(DENOM);
    encode_string(out, denom);
    out.extend_from_slice(VALUE);
    encode_string(out, amount.as_bytes());
    out.push(b'}');
}

/// Encode a Balance or Supply response with a decimal SDK amount.
#[must_use]
pub fn single_coin(denom: &[u8], amount: &str) -> Vec<u8> {
    let mut out = OBJECT.to_vec();
    coin(&mut out, denom, amount);
    out.push(b'}');
    out
}

/// The complete encoded result would exceed the application's byte budget.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResponseTooLarge;

impl fmt::Display for ResponseTooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bank response exceeds byte budget")
    }
}

impl core::error::Error for ResponseTooLarge {}

/// Incrementally encode `AllBalances` without retaining a second list of coins.
/// Each push checks space for its complete row and the closing delimiters.
#[derive(Debug)]
pub struct AllBalances {
    out: Vec<u8>,
    limit: usize,
}

impl AllBalances {
    /// Start an empty result. The limit includes the JSON envelope.
    ///
    /// # Errors
    /// Returns `ResponseTooLarge` if even an empty array would exceed the limit.
    pub fn new(limit: usize) -> Result<Self, ResponseTooLarge> {
        if limit < LIST.len() + END.len() {
            return Err(ResponseTooLarge);
        }
        Ok(Self {
            out: LIST.to_vec(),
            limit: limit.min(isize::MAX as usize),
        })
    }

    /// Append one denomination and its canonical base-ten amount.
    ///
    /// # Errors
    /// An oversized row leaves the buffer unchanged. Propagate the error
    /// to the caller so a contract never receives a truncated list.
    pub fn push(&mut self, denom: &[u8], amount: &str) -> Result<(), ResponseTooLarge> {
        let separator = self.out.len() != LIST.len();
        let row = DENOM.len() + VALUE.len() + 1 + usize::from(separator);
        let total = self
            .out
            .len()
            .saturating_add(row + END.len())
            .saturating_add(encoded_string_len(denom))
            .saturating_add(encoded_string_len(amount.as_bytes()));
        if total > self.limit {
            return Err(ResponseTooLarge);
        }
        if separator {
            self.out.push(b',');
        }
        coin(&mut self.out, denom, amount);
        Ok(())
    }

    /// Finish the JSON response, including the empty array if there were no rows.
    #[must_use]
    pub fn finish(mut self) -> Vec<u8> {
        self.out.extend_from_slice(END);
        self.out
    }
}
