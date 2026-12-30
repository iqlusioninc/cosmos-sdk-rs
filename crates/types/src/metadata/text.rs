//! The bank event payload is gogoproto compact text, including its final space.

use alloc::string::String;
use core::fmt::Write as _;

use super::{Record, Unit};

impl Record<'_> {
    /// Reproduce the SDK's `bank.Metadata.String()` for token factory events.
    ///
    /// Preserve the wire order of denomination units and their aliases. This
    /// formats the record as provided, without running metadata validation.
    #[must_use]
    pub fn compact_text<'a>(self, units: impl IntoIterator<Item = Unit<'a>>) -> String {
        let mut out = String::new();
        scalar(&mut out, "description", self.description);
        for unit in units {
            out.push_str("denom_units:<");
            scalar(&mut out, "denom", unit.denom);
            if unit.exponent != 0 {
                let _ = write!(out, "exponent:{} ", unit.exponent);
            }
            for alias in unit.aliases {
                // Repeated fields retain even empty elements.
                quoted(&mut out, "aliases", alias);
            }
            out.push_str("> ");
        }
        scalar(&mut out, "base", self.metadata.base);
        scalar(&mut out, "display", self.metadata.display);
        scalar(&mut out, "name", self.metadata.name);
        scalar(&mut out, "symbol", self.metadata.symbol);
        scalar(&mut out, "uri", self.uri);
        scalar(&mut out, "uri_hash", self.uri_hash);
        out
    }
}

fn scalar(out: &mut String, name: &str, value: &str) {
    if !value.is_empty() {
        quoted(out, name, value);
    }
}

fn quoted(out: &mut String, name: &str, value: &str) {
    out.push_str(name);
    out.push_str(":\"");
    // gogoproto escapes the bytes of a UTF-8 string individually.
    for byte in value.bytes() {
        match byte {
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b' '..=b'~' => out.push(char::from(byte)),
            _ => {
                let _ = write!(out, "\\{byte:03o}");
            }
        }
    }
    out.push_str("\" ");
}
