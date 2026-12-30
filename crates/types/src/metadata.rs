//! Bank metadata validation, genesis exceptions and token factory event text.

mod text;

use alloc::{collections::BTreeSet, string::String};
use core::fmt;
use sha2::{Digest, Sha256};

use crate::DenomRules;
use cosmos_sdk_version::SdkVersion;

/// Fields checked by ordinary bank metadata validation.
#[derive(Clone, Copy, Debug)]
pub struct Metadata<'a> {
    /// Human-readable token name.
    pub name: &'a str,
    /// Short token symbol.
    pub symbol: &'a str,
    /// Unit of account in the bank store.
    pub base: &'a str,
    /// Preferred denomination for display.
    pub display: &'a str,
}

/// Complete bank metadata apart from the iterator of denomination units.
#[derive(Clone, Copy, Debug)]
pub struct Record<'a> {
    /// The fields checked by ordinary bank metadata validation.
    pub metadata: Metadata<'a>,
    /// Longer description stored with the bank metadata.
    pub description: &'a str,
    /// URI for additional token information.
    pub uri: &'a str,
    /// Hash of the URI contents.
    pub uri_hash: &'a str,
}

/// Backwards-compatible name for the full record used during genesis import.
pub use Record as GenesisMetadata;

/// One denomination unit in the original message order.
#[derive(Clone, Copy, Debug)]
pub struct Unit<'a> {
    /// Unit denomination.
    pub denom: &'a str,
    /// Power of ten relative to the base.
    pub exponent: u32,
    /// Alternative names, unique within this unit.
    pub aliases: &'a [String],
}

/// The first failed validation, with the original offending text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error<'a> {
    /// Name is empty after trimming whitespace.
    BlankName,
    /// Symbol is empty after trimming whitespace.
    BlankSymbol,
    /// Base denomination fails the selected SDK's rules.
    InvalidBase(&'a str),
    /// Display denomination fails the selected SDK's rules.
    InvalidDisplay(&'a str),
    /// The first unit differs from the base.
    FirstUnit(&'a str),
    /// The first unit has a nonzero exponent.
    BaseExponent(&'a str),
    /// Exponents must strictly increase.
    ExponentOrder,
    /// A denomination was already listed.
    DuplicateUnit(&'a str),
    /// A unit fails the selected SDK's denomination rules.
    InvalidUnit(&'a str),
    /// An alias was used twice in a single unit.
    DuplicateAlias(&'a str),
    /// The named unit contains an empty or whitespace-only alias.
    BlankAlias(&'a str),
    /// The display denomination has no matching unit.
    MissingDisplay(&'a str),
}

impl fmt::Display for Error<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlankName => f.write_str("name field cannot be blank"),
            Self::BlankSymbol => f.write_str("symbol field cannot be blank"),
            Self::InvalidBase(d) => write!(f, "invalid metadata base denom: invalid denom: {d}"),
            Self::InvalidDisplay(d) => {
                write!(f, "invalid metadata display denom: invalid denom: {d}")
            }
            Self::FirstUnit(d) => write!(
                f,
                "metadata's first denomination unit must be the one with base denom '{d}'"
            ),
            Self::BaseExponent(d) => {
                write!(f, "the exponent for base denomination unit {d} must be 0")
            }
            Self::ExponentOrder => f.write_str("denom units should be sorted asc by exponent"),
            Self::DuplicateUnit(d) => write!(f, "duplicate denomination unit {d}"),
            Self::InvalidUnit(d) => write!(f, "invalid denom unit: invalid denom: {d}"),
            Self::DuplicateAlias(a) => write!(f, "duplicate denomination unit alias {a}"),
            Self::BlankAlias(d) => write!(f, "alias for denom unit {d} cannot be blank"),
            Self::MissingDisplay(d) => write!(
                f,
                "metadata must contain a denomination unit with display denom '{d}'"
            ),
        }
    }
}

impl core::error::Error for Error<'_> {}

impl<'a> Unit<'a> {
    /// Validate one unit in isolation. Alias comparison uses the exact
    /// stored text. Trimming applies only to the blank check.
    ///
    /// # Errors
    ///
    /// Returns the first invalid denomination, duplicate or blank alias.
    pub fn validate(self, rules: DenomRules) -> Result<(), Error<'a>> {
        rules
            .validate(self.denom)
            .map_err(|_| Error::InvalidUnit(self.denom))?;
        let mut seen = BTreeSet::new();
        for alias in self.aliases {
            if !seen.insert(alias.as_str()) {
                return Err(Error::DuplicateAlias(alias));
            }
            if alias.trim().is_empty() {
                return Err(Error::BlankAlias(self.denom));
            }
        }
        Ok(())
    }
}

impl<'a> Metadata<'a> {
    /// Validate the original sequence once. The first unit must be the
    /// base. An empty sequence reaches the missing display check.
    ///
    /// # Errors
    ///
    /// Returns the same first field or unit failure as the bank keeper.
    pub fn validate(
        self,
        rules: DenomRules,
        units: impl IntoIterator<Item = Unit<'a>>,
    ) -> Result<(), Error<'a>> {
        if self.name.trim().is_empty() {
            return Err(Error::BlankName);
        }
        if self.symbol.trim().is_empty() {
            return Err(Error::BlankSymbol);
        }
        rules
            .validate(self.base)
            .map_err(|_| Error::InvalidBase(self.base))?;
        rules
            .validate(self.display)
            .map_err(|_| Error::InvalidDisplay(self.display))?;
        let mut previous = None;
        let mut seen = BTreeSet::new();
        for unit in units {
            match previous {
                None if unit.denom != self.base => return Err(Error::FirstUnit(self.base)),
                None if unit.exponent != 0 => return Err(Error::BaseExponent(self.base)),
                Some(last) if unit.exponent <= last => return Err(Error::ExponentOrder),
                _ => previous = Some(unit.exponent),
            }
            if !seen.insert(unit.denom) {
                return Err(Error::DuplicateUnit(unit.denom));
            }
            unit.validate(rules)?;
        }
        if !seen.contains(self.display) {
            return Err(Error::MissingDisplay(self.display));
        }
        Ok(())
    }
}

impl<'a> Record<'a> {
    /// Validate bank metadata during genesis import for the selected SDK.
    /// Celestia v0.53.11 accepts the exact metadata shape written for an IBC
    /// voucher even though ordinary metadata validation rejects its base/unit
    /// relationship. Other SDK releases use ordinary validation unchanged.
    ///
    /// # Errors
    ///
    /// Returns the ordinary metadata validation error unless the selected
    /// release recognizes this exact IBC transfer metadata shape.
    pub fn validate_genesis(
        self,
        sdk: SdkVersion,
        rules: DenomRules,
        units: impl IntoIterator<Item = Unit<'a>> + Clone,
    ) -> Result<(), Error<'a>> {
        match self.metadata.validate(rules, units.clone()) {
            Ok(()) => Ok(()),
            Err(_)
                if sdk.accepts_ibc_transfer_metadata_in_genesis()
                    && self.is_ibc_transfer_metadata(units) =>
            {
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn is_ibc_transfer_metadata(self, units: impl IntoIterator<Item = Unit<'a>>) -> bool {
        let mut units = units.into_iter();
        let Some(unit) = units.next() else {
            return false;
        };
        if units.next().is_some()
            || unit.exponent != 0
            || !unit.aliases.is_empty()
            || !self.uri.is_empty()
            || !self.uri_hash.is_empty()
        {
            return false;
        }

        let display = self.metadata.display;
        let Some(path) = display
            .strip_suffix(unit.denom)
            .and_then(|s| s.strip_suffix('/'))
        else {
            return false;
        };
        if !valid_ibc_trace_path(path) {
            return false;
        }
        let mut denom_parts = unit.denom.splitn(3, '/');
        let _ = denom_parts.next();
        if denom_parts.next().is_some_and(is_valid_ibc_channel_id) {
            return false;
        }

        let digest = Sha256::digest(display.as_bytes());
        self.metadata.base == alloc::format!("ibc/{digest:X}")
            && self.description.strip_prefix("IBC token from ") == Some(display)
            && self.metadata.name.strip_suffix(" IBC token") == Some(display)
            && crate::unicode::go_uppercase(unit.denom.as_bytes()) == self.metadata.symbol
    }
}

fn valid_ibc_trace_path(path: &str) -> bool {
    let mut segments = path.split('/');
    let mut pairs = 0;
    while let Some(port) = segments.next() {
        let Some(channel) = segments.next() else {
            return false;
        };
        if !valid_ibc_port_id(port) || !is_valid_ibc_channel_id(channel) {
            return false;
        }
        pairs += 1;
    }
    pairs > 0
}

fn valid_ibc_port_id(id: &str) -> bool {
    (2..=128).contains(&id.len())
        && id.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '.' | '_' | '+' | '-' | '#' | '[' | ']' | '<' | '>')
        })
}

/// An ICS-20 channel in an IBC voucher path. Both the genesis metadata
/// exception and the transfer keeper check the original spelling. The
/// twenty-digit limit includes any leading zeroes.
#[must_use]
pub fn is_valid_ibc_channel_id(id: &str) -> bool {
    let Some(number) = id.strip_prefix("channel-") else {
        return false;
    };
    number.len() <= 20 && go_compat_strconv::parse_uint(number.as_bytes(), 10, 64).is_ok()
}
