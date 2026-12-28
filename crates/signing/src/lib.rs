//! Direct, auxiliary and legacy Amino JSON sign documents for the Cosmos SDK.
//!
//! The application selects its release's message and fee encoders and
//! validates the transaction. This crate writes the common document in a
//! fixed order, preserving the caller's representation of Go strings.
#![no_std]

extern crate alloc;

mod direct;
pub use direct::Direct;

use alloc::string::{String, ToString};

/// Encode a Rust string as Go's HTML-safe JSON string, including quotes.
pub fn json_string(out: &mut String, value: &str) {
    json_bytes(out, value.as_bytes(), String::push);
}

/// Encode a Go string. Each invalid byte produces its own escaped
/// replacement character. An actual Unicode replacement character stays
/// literal. The callback can preserve a caller's internal string encoding.
pub fn json_bytes(out: &mut String, bytes: &[u8], push: fn(&mut String, char)) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push('"');
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                '<' => out.push_str("\\u003c"),
                '>' => out.push_str("\\u003e"),
                '&' => out.push_str("\\u0026"),
                '\u{2028}' => out.push_str("\\u2028"),
                '\u{2029}' => out.push_str("\\u2029"),
                c if c < ' ' => {
                    let n = c as usize;
                    out.push_str("\\u00");
                    out.push(char::from(HEX[n >> 4]));
                    out.push(char::from(HEX[n & 15]));
                }
                c => push(out, c),
            }
        }
        for _ in chunk.invalid() {
            out.push_str("\\ufffd");
        }
    }
    out.push('"');
}

/// Extra transaction body fields in upstream SDK v0.53. Earlier sign
/// modes use the default, which emits neither field.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Extensions {
    /// SDK-formatted RFC 3339 timestamp, if supplied.
    pub timeout_timestamp: Option<String>,
    /// Whether the transaction permits unordered execution.
    pub unordered: bool,
}

/// The outer sign document. Fee coins and messages remain in wire order.
/// Their concrete types and JSON representation are application-specific.
pub struct SignDoc<'a, C, M> {
    /// Signer's account number.
    pub account_number: u64,
    /// Signing chain.
    pub chain_id: &'a str,
    /// Fee coins, including an empty list for a zero fee.
    pub amount: &'a [C],
    /// Requested gas.
    pub gas: u64,
    /// Fee granter or an empty string.
    pub granter: &'a str,
    /// Explicit fee payer or an empty string.
    pub payer: &'a str,
    /// Transaction memo.
    pub memo: &'a str,
    /// Transaction messages.
    pub messages: &'a [M],
    /// Signer sequence.
    pub sequence: u64,
    /// Timeout block height, or zero for no height limit.
    pub timeout_height: u64,
}

fn number(out: &mut String, value: u64) {
    out.push('"');
    out.push_str(&value.to_string());
    out.push('"');
}

impl<C, M> SignDoc<'_, C, M> {
    /// Encode in SDK field order. Each item writer appends one complete
    /// JSON value. Read extensions last to preserve SDK error precedence.
    ///
    /// # Errors
    ///
    /// Returns the first coin, message or extension encoding error.
    pub fn encode<E>(
        &self,
        quote: fn(&mut String, &str),
        mut coin: impl FnMut(&C, &mut String) -> Result<(), E>,
        mut message: impl FnMut(usize, &M, &mut String) -> Result<(), E>,
        extensions: impl FnOnce() -> Result<Extensions, E>,
    ) -> Result<String, E> {
        let mut out = String::from("{\"account_number\":");
        number(&mut out, self.account_number);
        out.push_str(",\"chain_id\":");
        quote(&mut out, self.chain_id);
        out.push_str(",\"fee\":{\"amount\":[");
        for (i, item) in self.amount.iter().enumerate() {
            if i != 0 {
                out.push(',');
            }
            coin(item, &mut out)?;
        }
        out.push_str("],\"gas\":");
        number(&mut out, self.gas);
        if !self.granter.is_empty() {
            out.push_str(",\"granter\":");
            quote(&mut out, self.granter);
        }
        if !self.payer.is_empty() {
            out.push_str(",\"payer\":");
            quote(&mut out, self.payer);
        }
        out.push_str("},\"memo\":");
        quote(&mut out, self.memo);
        out.push_str(",\"msgs\":");
        if self.messages.is_empty() {
            out.push_str("null");
        } else {
            out.push('[');
            for (i, item) in self.messages.iter().enumerate() {
                if i != 0 {
                    out.push(',');
                }
                message(i, item, &mut out)?;
            }
            out.push(']');
        }
        out.push_str(",\"sequence\":");
        number(&mut out, self.sequence);
        if self.timeout_height != 0 {
            out.push_str(",\"timeout_height\":");
            number(&mut out, self.timeout_height);
        }
        let extra = extensions()?;
        if let Some(timestamp) = extra.timeout_timestamp {
            out.push_str(",\"timeout_timestamp\":");
            quote(&mut out, &timestamp);
        }
        if extra.unordered {
            out.push_str(",\"unordered\":true");
        }
        out.push('}');
        Ok(out)
    }
}
