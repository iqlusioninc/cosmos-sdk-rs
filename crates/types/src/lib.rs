//! Cosmos SDK value checks shared by module and transaction handlers.
//!
//! Keep denomination validation separate from amount decoding. In particular,
//! callers must check each amount before looking at the next denomination.
#![no_std]

extern crate alloc;

pub mod address;
pub mod coins;
pub mod governance;
pub mod metadata;
pub mod time;
pub mod tokenfactory;
pub mod tx;
pub mod unicode;

use core::cmp::Ordering;

use cosmos_sdk_version::SdkVersion;
use unicode_general_category::{GeneralCategory, get_general_category};

/// Coin denomination rules in the SDK's default configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DenomRules {
    /// ASCII letters, digits and the five SDK separators.
    Standard,
    /// Osmosis v33 also allows Unicode 15 letters and decimal digits
    /// after the initial ASCII letter.
    Osmosis,
}

/// First error in one denomination or its position in a coin list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DenomError {
    /// A denomination must be 3 to 128 bytes long, inclusive.
    Length,
    /// The first letter or a subsequent character is invalid.
    Syntax,
    /// Repeats a prior denomination under the selected SDK ordering rules.
    Duplicate,
    /// Precedes its neighbor in byte order.
    Unsorted,
}

impl DenomRules {
    /// Select the SDK's default coin validator. Applications with a custom
    /// replacement for the SDK's denomination regexp must supply their own.
    #[must_use]
    pub const fn for_sdk(sdk: SdkVersion) -> Self {
        match sdk {
            SdkVersion::Celestia(_) | SdkVersion::UpstreamV0_53_9 => Self::Standard,
            SdkVersion::OsmosisV0_50_14V30 => Self::Osmosis,
        }
    }

    /// Validate a denomination without allocating or normalizing it.
    ///
    /// # Errors
    ///
    /// Returns a length or syntax error for an invalid denomination.
    pub fn validate(self, denom: &str) -> Result<(), DenomError> {
        if !(3..=128).contains(&denom.len()) {
            return Err(DenomError::Length);
        }
        // MatchDenom inspects byte zero, then iterates runes starting at
        // byte one. For valid UTF-8 the leading letter must be ASCII.
        if !denom.as_bytes()[0].is_ascii_alphabetic() {
            return Err(DenomError::Syntax);
        }
        let tail = &denom[1..];
        let valid = match self {
            Self::Standard => tail.bytes().all(ascii),
            Self::Osmosis => tail.chars().all(osmosis),
        };
        if valid {
            Ok(())
        } else {
            Err(DenomError::Syntax)
        }
    }

    /// Check one entry of a strictly sorted coin list in SDK error order.
    /// Use an empty previous denomination for the first entry.
    ///
    /// # Errors
    ///
    /// A malformed denomination takes precedence over ordering errors.
    pub fn validate_next(self, previous: &str, denom: &str) -> Result<(), DenomError> {
        self.validate(denom)?;
        match denom.cmp(previous) {
            Ordering::Greater => Ok(()),
            Ordering::Equal => Err(DenomError::Duplicate),
            Ordering::Less => Err(DenomError::Unsorted),
        }
    }
}

fn ascii(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b':' | b'.' | b'_' | b'-')
}

fn osmosis(c: char) -> bool {
    if c.is_ascii() {
        return ascii(c as u8);
    }
    // Go uses unicode.IsLetter and unicode.IsDigit. Alphabetic and
    // Numeric include extra categories such as marks and fractions.
    matches!(
        get_general_category(c),
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
            | GeneralCategory::DecimalNumber
    )
}
