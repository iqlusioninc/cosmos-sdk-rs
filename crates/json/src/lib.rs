//! Go JSON compatibility and Cosmos SDK-specific projections.
//!
//! The byte codec and value tree are shared with users of `go-compat-json`.
//! The SDK supplies governance rules and the optional typed host schema.
#![no_std]

extern crate alloc;

#[doc(inline)]
pub use go_compat_json::{
    Escaping, compact, decode, encode_sorted_string, encode_string, encoded_string_len,
    escape_encoded, float64, json_bytes, json_runes, json_string, marshal_ordered, marshal_sorted,
    normalize,
};

pub mod governance;
#[cfg(feature = "structs")]
pub mod structure;
