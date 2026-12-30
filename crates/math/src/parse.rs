//! Go integer literal syntax and the SDK conversion bound.
//!
//! `cosmossdk.io/math` uses base zero for signed integer amounts and
//! base ten for a decimal's digit run. Both consume the entire input.

pub use go_compat_big::{Base, ScanError, parse_go_big_int};
use num_bigint::BigInt;

// Even LegacyDec fits within 316 binary digits. Keep a small margin for
// exact overflow diagnostics, but never grow the accumulator with the wire size.
const SIGNIFICANT_DIGITS_MAX: usize = 320;

/// Parse an SDK amount with a fixed bound on the conversion workspace.
/// The caller still applies the range of its specific numeric type. This
/// leaves exact bit lengths available for ordinary out-of-range values.
///
/// # Errors
///
/// Invalid syntax takes precedence over a too-long value.
pub fn bounded(s: &[u8], base: Base) -> Result<BigInt, ScanError> {
    go_compat_big::parse_bounded(s, base, SIGNIFICANT_DIGITS_MAX)
}

pub(crate) fn amount(s: &[u8], base: Base) -> crate::Result<BigInt> {
    bounded(s, base).map_err(|error| match error {
        ScanError::TooLong => crate::MathError::IntOutOfRange,
        ScanError::Syntax => crate::MathError::InvalidInt(String::from_utf8_lossy(s).into_owned()),
    })
}

#[cfg(test)]
mod literal_tests {
    use super::{Base, parse_go_big_int};
    use num_bigint::BigInt;

    fn auto(s: &str) -> Option<String> {
        parse_go_big_int(s.as_bytes(), Base::Auto).map(|v| v.to_string())
    }

    /// Go literal prefixes, signs and separators must round-trip through the adapter.
    #[test]
    fn go_literal_syntax() {
        assert_eq!(auto("0").as_deref(), Some("0"));
        assert_eq!(auto("-0").as_deref(), Some("0"));
        assert_eq!(auto("0x1F").as_deref(), Some("31"));
        assert_eq!(auto("0b101").as_deref(), Some("5"));
        assert_eq!(auto("017").as_deref(), Some("15"));
        assert_eq!(auto("0_7").as_deref(), Some("7"));
        assert_eq!(auto("1_000").as_deref(), Some("1000"));
        assert_eq!(auto("0x_1").as_deref(), Some("1"));
        assert_eq!(auto("08"), None);
        assert_eq!(auto("0_"), None);
        assert_eq!(auto("_1"), None);
        assert_eq!(auto("1__0"), None);
        assert_eq!(auto("0x"), None);
        assert_eq!(auto(""), None);
        assert_eq!(auto("-"), None);
        assert_eq!(auto(" 1"), None);
    }

    /// Plain decimal input rejects the separators and prefixes of base zero.
    #[test]
    fn base_ten() {
        let p = |s: &str| parse_go_big_int(s.as_bytes(), Base::Ten);
        assert_eq!(p("+12"), Some(BigInt::from(12)));
        assert_eq!(p("-12"), Some(BigInt::from(-12)));
        assert_eq!(p("0x1"), None);
        assert_eq!(p("1_0"), None);
        assert_eq!(p("007"), Some(BigInt::from(7)));
    }
}

#[cfg(test)]
mod bounded_tests {
    use crate::{Int, LegacyDec, MathError};

    // Validate the entire literal and ignore leading zeroes, even beyond the working buffer.
    #[test]
    fn overflow_preserves_syntax_precedence() {
        let digits = "9".repeat(2048);
        assert_eq!(
            Int::unmarshal(digits.as_bytes()),
            Err(MathError::IntOutOfRange)
        );
        assert_eq!(
            LegacyDec::unmarshal(digits.as_bytes()),
            Err(MathError::DecOutOfRange)
        );
        assert!(matches!(
            Int::unmarshal(format!("{digits}_").as_bytes()),
            Err(MathError::InvalidInt(_))
        ));
        let padded = format!("-0x{}f", "0_".repeat(1024));
        assert_eq!(Int::unmarshal(padded.as_bytes()), Int::parse("-15"));
    }
}
