//! Store the trace and bank metadata for an incoming ICS-20 voucher.
//!
//! Receipt, refund and return-to-source have different keeper paths.
//! Only a receipt that mints a voucher performs this registration.

mod upper;

use crate::IbcGo;
use alloc::{string::String, vec::Vec};
use prost::encoding::{WireType, encode_key, encode_varint};

/// The transfer key includes its versioned prefix. The bank keeper takes
/// the local denomination and builds its own metadata key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry<'a> {
    /// Transfer store trace or denomination key.
    Trace(&'a [u8]),
    /// Bank metadata for the local voucher.
    Metadata(&'a str),
}

/// Cache used by the receiving application. Existing entries are preserved.
pub trait Keeper {
    /// Includes missing proofs, gas exhaustion and storage errors.
    type Error;

    /// Check for this entry, including writes in the current message.
    ///
    /// # Errors
    ///
    /// Propagate a failed lookup. Only proven absence allows creation.
    fn has(&mut self, entry: Entry<'_>) -> Result<bool, Self::Error>;

    /// Stage one encoded record for commit with the voucher transfer.
    ///
    /// # Errors
    ///
    /// Propagate a failed cache write.
    fn set(&mut self, entry: Entry<'_>, value: Vec<u8>) -> Result<(), Self::Error>;
}

/// The receiving application's validated path and original denomination
/// bytes. The bank name and store key share one trace hash.
pub struct Voucher<'a> {
    host: IbcGo,
    path: &'a str,
    base: &'a [u8],
    hash: [u8; 32],
    denom: String,
}

impl<'a> Voucher<'a> {
    /// Build a voucher from complete port/channel pairs after the
    /// application has decided to mint. Returns None for incomplete paths.
    #[must_use]
    pub fn new(host: IbcGo, path: &'a str, base: &'a [u8]) -> Option<Self> {
        let mut hops = path.split('/');
        while let Some(port) = hops.next() {
            if port.is_empty() || hops.next()?.is_empty() {
                return None;
            }
        }
        let hash = super::trace_hash(path, base);
        let denom = super::voucher_name(&hash);
        Some(Self {
            host,
            path,
            base,
            hash,
            denom,
        })
    }

    /// Full hash in transfer events and trace keys.
    #[must_use]
    pub const fn hash(&self) -> &[u8; 32] {
        &self.hash
    }

    /// Local bank denomination for minting and sending the voucher.
    #[must_use]
    pub fn denom(&self) -> &str {
        &self.denom
    }

    /// Encode the v8 path and base, or the v10 base and repeated hops.
    #[must_use]
    pub fn trace_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        match self.host {
            IbcGo::V8 => {
                field(1, self.path.as_bytes(), &mut bytes);
                field(2, self.base, &mut bytes);
            }
            IbcGo::V10 => {
                field(1, self.base, &mut bytes);
                let mut hop = Vec::new();
                let mut parts = self.path.split('/');
                while let (Some(port), Some(channel)) = (parts.next(), parts.next()) {
                    hop.clear();
                    field(1, port.as_bytes(), &mut hop);
                    field(2, channel.as_bytes(), &mut hop);
                    field(3, &hop, &mut bytes);
                }
            }
        }
        bytes
    }

    /// Check the two entries independently and write only missing records.
    /// Metadata is encoded only on its first use.
    ///
    /// # Errors
    ///
    /// Stops at the first keeper failure. The caller must discard the
    /// message cache on any error, including a later mint or send failure.
    pub fn register<K: Keeper>(&self, keeper: &mut K) -> Result<(), K::Error> {
        let key = self.host.denom_key(&self.hash);
        let trace = Entry::Trace(&key);
        if !keeper.has(trace)? {
            keeper.set(trace, self.trace_bytes())?;
        }
        let bank = Entry::Metadata(&self.denom);
        if !keeper.has(bank)? {
            keeper.set(bank, metadata_bytes(self.path, self.base, &self.denom))?;
        }
        Ok(())
    }
}

// The transfer keeper encodes Go strings as raw length-delimited bytes.
// Keep ill-formed input byte-for-byte in all fields except the symbol.
fn field(number: u32, value: &[u8], out: &mut Vec<u8>) {
    if !value.is_empty() {
        encode_key(number, WireType::LengthDelimited, out);
        encode_varint(value.len() as u64, out);
        out.extend_from_slice(value);
    }
}

/// Encode bank metadata for the transfer module, including migrations
/// which can supply an empty path. The sole denomination unit is the
/// original base with exponent zero and no aliases.
#[must_use]
pub fn metadata_bytes(path: &str, base: &[u8], local: &str) -> Vec<u8> {
    let mut display = Vec::new();
    if !path.is_empty() {
        display.extend_from_slice(path.as_bytes());
        display.push(b'/');
    }
    display.extend_from_slice(base);
    let mut out = Vec::new();
    let mut buf = Vec::from(&b"IBC token from "[..]);
    buf.extend_from_slice(&display);
    field(1, &buf, &mut out);
    buf.clear();
    field(1, base, &mut buf);
    // An empty base still produces one empty unit message.
    encode_key(2, WireType::LengthDelimited, &mut out);
    encode_varint(buf.len() as u64, &mut out);
    out.extend_from_slice(&buf);
    field(3, local.as_bytes(), &mut out);
    field(4, &display, &mut out);
    display.extend_from_slice(b" IBC token");
    field(5, &display, &mut out);
    field(6, symbol(base).as_bytes(), &mut out);
    out
}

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
pub fn symbol(base: &[u8]) -> String {
    let mut result = String::with_capacity(base.len());
    for chunk in base.utf8_chunks() {
        result.extend(chunk.valid().chars().map(to_upper));
        result.extend(chunk.invalid().iter().map(|_| char::REPLACEMENT_CHARACTER));
    }
    result
}
