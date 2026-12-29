//! Normalization for SDK fields decoded through a Go interface.

use alloc::{
    collections::{BTreeMap, btree_map},
    string::String,
    vec::Vec,
};
use core::slice;

use crate::{
    decode::{Kind, Value, parse},
    float64, json_string,
};

const OUT_OF_RANGE: &str = "number outside float64 range";

enum Frame<'a> {
    Array(slice::Iter<'a, Value>),
    Object(btree_map::IntoIter<&'a str, &'a Value>),
}

impl<'a> Frame<'a> {
    fn object(fields: &'a [(String, Value)]) -> Result<Self, String> {
        let mut sorted = BTreeMap::new();
        for (key, value) in fields {
            // Go decodes every field before the last value wins. A
            // discarded field can still contain a number out of range.
            if let Some(old) = sorted.insert(key.as_str(), value) {
                let valid = old.all(|node| match &node.kind {
                    Kind::Number(text) => text.parse().is_ok_and(f64::is_finite),
                    _ => true,
                });
                if !valid {
                    return Err(OUT_OF_RANGE.into());
                }
            }
        }
        Ok(Self::Object(sorted.into_iter()))
    }

    fn next(&mut self, out: &mut String, first: bool) -> Option<&'a Value> {
        let (key, value) = match self {
            Self::Array(items) => (None, items.next()?),
            Self::Object(fields) => {
                let (key, value) = fields.next()?;
                (Some(key), value)
            }
        };
        if !first {
            out.push(',');
        }
        if let Some(key) = key {
            json_string(out, key);
            out.push(':');
        }
        Some(value)
    }

    fn delimiters(&self) -> (char, char) {
        match self {
            Self::Array(_) => ('[', ']'),
            Self::Object(_) => ('{', '}'),
        }
    }
}

/// Decode into a generic Go JSON value and marshal it again, as for
/// `cosmosInlineJSON`. Sort object keys, keep the last value for each
/// decoded key, and pass numbers through `float64`. Array order is stable.
///
/// Typed integer fields and messages passed verbatim to a contract
/// require their original encoding.
///
/// # Errors
/// Returns a syntax error or an error if any number overflows `float64`.
pub fn normalize(input: &[u8]) -> Result<String, String> {
    let root = parse(input)?;
    let mut out = String::with_capacity(input.len());
    let mut stack = Vec::new();
    let mut current = &root;
    loop {
        let container = match &current.kind {
            Kind::Array(items) => Some(Frame::Array(items.iter())),
            Kind::Object(fields) => Some(Frame::object(fields)?),
            Kind::Number(text) => {
                let number = text.parse().ok().and_then(float64).ok_or(OUT_OF_RANGE)?;
                out.push_str(&number);
                None
            }
            Kind::Null => {
                out.push_str("null");
                None
            }
            Kind::Bool(b) => {
                out.push_str(if *b { "true" } else { "false" });
                None
            }
            Kind::String(s) => {
                json_string(&mut out, s);
                None
            }
        };

        if let Some(mut frame) = container {
            let (open, close) = frame.delimiters();
            out.push(open);
            if let Some(child) = frame.next(&mut out, true) {
                stack.push(frame);
                current = child;
                continue;
            }
            out.push(close);
        }

        // This value is complete. Close any finished parents and then
        // resume at the first ancestor that has another child.
        loop {
            let Some(parent) = stack.last_mut() else {
                return Ok(out);
            };
            if let Some(child) = parent.next(&mut out, false) {
                current = child;
                break;
            }
            out.push(parent.delimiters().1);
            stack.pop();
        }
    }
}
