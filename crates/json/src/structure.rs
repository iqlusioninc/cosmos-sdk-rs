//! Go field projection with the Cosmos SDK's JSON amount decoder.
//!
//! Use [`INT`] as the schema for `math.Int`. The generic decoder walks a
//! fixed host schema and invokes this method on each matching member.

use alloc::{format, string::ToString};
use cosmos_sdk_math::{Int, MathError};
use go_compat_strings::quote_bytes;

#[doc(inline)]
pub use go_compat_json::structure::{
    Check, Error, Fail, Fields, Result, Struct, TextMethod, Type, read,
};

/// A Cosmos SDK amount. An omitted field stays null. An explicit null
/// runs the SDK's method with an empty string and fails.
pub const INT: Type = Type::TextMethod("math.Int", read_int);

fn read_int(text: &str) -> Result<serde_json::Value> {
    let amount = Int::parse(text).map_err(|error| {
        // SDK UnmarshalJSON uses big.Int.UnmarshalText's diagnostic.
        let detail = match error {
            MathError::InvalidInt(_) => format!(
                "math/big: cannot unmarshal {} into a *big.Int",
                quote_bytes(text.as_bytes()),
            ),
            MathError::IntOutOfRange => format!("integer out of range: {text}"),
            other => other.to_string(),
        };
        Fail::Error(detail.into())
    })?;
    Ok(amount.to_string().into())
}
