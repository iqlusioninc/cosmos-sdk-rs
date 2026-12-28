//! Wasmd host calls, gas charges and bounded compiled module reuse.
//!
//! Select the wasmd release independently of the SDK version, Bech32 prefix
//! and application verifier. No chain configuration is stored globally.
#![no_std]

extern crate alloc;

pub mod bank;
mod cache;
pub mod errors;
pub mod events;
pub mod staking;
pub use cache::ModuleCache;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use bech32::{ToBase32 as _, Variant};
use cosmos_sdk_types::address::bech32::{self as sdk, Codec};

/// Default wasmd conversion from SDK gas to VM gas.
pub const GAS_MULTIPLIER: u64 = 140_000;
const HUMANIZE: u64 = 5 * GAS_MULTIPLIER;
const CANONICALIZE: u64 = 4 * GAS_MULTIPLIER;
const VALIDATE: u64 = HUMANIZE + CANONICALIZE;

/// Versions of wasmd whose host behavior is covered by the Go fixtures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// Charge both conversions even if decoding fails.
    V0_54_12,
    /// Charge just canonicalization when decoding fails.
    V0_60_11,
}

/// Application verifier installed in the SDK configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verifier {
    /// The SDK default accepts lengths 1 through 255.
    Sdk,
    /// Osmosis v33 permits 20-byte and 32-byte addresses only.
    Osmosis,
}

/// Wasmd host calls with an explicit application configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddressApi<'a> {
    /// Lowercase application account prefix.
    pub prefix: &'a str,
    /// Effective wasmd module version.
    pub version: Version,
    /// Chain-specific SDK address verifier.
    pub verifier: Verifier,
}

/// Host return value or user-visible error, paired with VM gas for either outcome.
pub type Call<T> = (Result<T, String>, u64);

struct Rejection(String);

impl From<sdk::Error> for Rejection {
    fn from(error: sdk::Error) -> Self {
        Self(error.to_string())
    }
}

impl Verifier {
    fn check(self, bytes: &[u8]) -> Result<(), Rejection> {
        if self == Self::Sdk || bytes.is_empty() {
            return sdk::verify_address_format(bytes).map_err(Into::into);
        }
        let reason = match bytes.len() {
            20 | 32 => return Ok(()),
            256.. => "address max length is 255",
            _ => "address length must be 20 or 32 bytes",
        };
        Err(Rejection(format!(
            "{reason}, got {}, {}: unknown address",
            bytes.len(),
            hex::encode(bytes)
        )))
    }
}

impl AddressApi<'_> {
    fn encode(self, bytes: &[u8]) -> Result<String, String> {
        bech32::encode(self.prefix, bytes.to_base32(), Variant::Bech32)
            .map_err(|error| error.to_string())
    }

    fn decode(self, input: &[u8]) -> Result<Vec<u8>, String> {
        Codec::Sdk(self.prefix)
            .decode_with(input, |raw| self.verifier.check(raw))
            .map_err(|error| error.0)
    }

    /// Convert a possibly uppercase address to raw address bytes.
    pub fn canonicalize(self, input: &[u8]) -> Call<Vec<u8>> {
        (self.decode(input), CANONICALIZE)
    }

    /// Verify the raw address before encoding it as lowercase Bech32.
    pub fn humanize(self, bytes: &[u8]) -> Call<String> {
        let result = self
            .verifier
            .check(bytes)
            .map_err(|error| error.0)
            .and_then(|()| self.encode(bytes));
        (result, HUMANIZE)
    }

    /// Require the original text to equal the normalized address.
    ///
    /// Both releases charge for the full check after successful decoding.
    pub fn validate(self, input: &[u8]) -> Call<()> {
        let canonical = match self.canonicalize(input).0 {
            Ok(canonical) => canonical,
            Err(error) => {
                let cost = match self.version {
                    Version::V0_54_12 => VALIDATE,
                    Version::V0_60_11 => CANONICALIZE,
                };
                return (Err(error), cost);
            }
        };
        let result = self.encode(&canonical).and_then(|encoded| {
            if encoded.as_bytes() == input {
                Ok(())
            } else {
                Err("address not normalized".into())
            }
        });
        (result, VALIDATE)
    }
}
