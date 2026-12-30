//! Unicode helpers pinned to the Go behavior used by supported SDKs.

use alloc::string::String;

#[path = "unicode_upper.rs"]
mod upper;

fn to_upper(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_uppercase();
    }
    let code = u32::from(c);
    let i = upper::UPPER.partition_point(|&(_, end, _, _)| end < code);
    if let Some(&(start, _, step, delta)) = upper::UPPER.get(i)
        && code >= start
        && (code - start) % step == 0
    {
        return char::from_u32(code.wrapping_add_signed(delta)).unwrap_or(c);
    }
    c
}

/// Apply Go's Unicode 15 simple uppercase mapping. Each invalid byte
/// becomes a separate replacement character.
#[must_use]
pub fn go_uppercase(input: &[u8]) -> String {
    let mut result = String::with_capacity(input.len());
    for chunk in input.utf8_chunks() {
        result.extend(chunk.valid().chars().map(to_upper));
        result.extend(chunk.invalid().iter().map(|_| char::REPLACEMENT_CHARACTER));
    }
    result
}
