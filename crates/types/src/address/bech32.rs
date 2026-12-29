//! Go Bech32 encoding, decoding and address error classification.
//!
//! Callers pass the original bytes. Go counts bytes for length checks and
//! reports a non-ASCII byte before doing any Unicode conversion. Each codec
//! takes its prefix explicitly, independent of other applications.

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Largest address accepted by the SDK default verifier, in bytes.
pub const MAX_ADDRESS_LEN: usize = u8::MAX as usize;

/// An invalid application prefix for the Bech32 encoder.
pub use ::bech32::Error as EncodeError;

/// Raw `bech32.ConvertAndEncode` for a configured application prefix.
/// This operation encodes even an empty payload. To format SDK addresses
/// use [`Codec::encode`], which returns the empty string in that case.
///
/// # Errors
/// The configured human-readable prefix must be valid Bech32.
pub fn convert_and_encode(prefix: &str, bytes: &[u8]) -> Result<String, EncodeError> {
    use ::bech32::{ToBase32 as _, Variant};
    ::bech32::encode(prefix, bytes.to_base32(), Variant::Bech32)
}

/// The SDK address entry point and the application's expected prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec<'a> {
    /// `AccAddressFromBech32` and its validator equivalents.
    Sdk(&'a str),
    /// The address codec used by x/auth, with a registered prefix error.
    Auth(&'a str),
}

/// Failure before the application adds its ABCI codes and stack frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Plain Go error with no registered SDK error code.
    Undefined(String),
    /// The prefix failed the x/auth codec check.
    Logic(String),
    /// A valid Bech32 encoding of an empty address.
    Empty,
    /// Address longer than one SDK length byte.
    TooLong(usize),
}

impl Error {
    /// The Go `%v` diagnostic for [`Codec::Sdk`] or [`Codec::Auth`].
    /// The two codecs share the default SDK length verifier. The auth
    /// codec also wraps a prefix mismatch. Use [`Self::detail`] for
    /// the ABCI constructor instead.
    #[must_use]
    pub fn sdk_diagnostic(&self, sdk: SdkVersion) -> String {
        let empty_line = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => 171,
            SdkVersion::Celestia(CelestiaSdk::V0_53_11) => 174,
            _ => 173,
        };
        let (file, line) = match self {
            Self::Empty => ("types/address.go", empty_line),
            Self::TooLong(_) => ("types/address.go", empty_line + 4),
            Self::Logic(_) if sdk != SdkVersion::Celestia(CelestiaSdk::V0_46) => {
                ("codec/address/bech32_codec.go", 37)
            }
            Self::Undefined(_) | Self::Logic(_) => return self.to_string(),
        };
        let module = sdk.module().trim_start_matches("github.com/");
        let tag = sdk.tag();
        format!("{self} [{module}@{tag}/{file}:{line}]")
    }

    /// Detail passed to the SDK error constructor, without the registered suffix.
    #[must_use]
    pub fn detail(&self) -> Cow<'_, str> {
        match self {
            Self::Undefined(message) | Self::Logic(message) => Cow::Borrowed(message),
            Self::Empty => Cow::Borrowed("addresses cannot be empty"),
            Self::TooLong(size) => Cow::Owned(format!(
                "address max length is {MAX_ADDRESS_LEN}, got {size}"
            )),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail())?;
        match self {
            Self::Undefined(_) => Ok(()),
            Self::Logic(_) => f.write_str(": internal logic error"),
            Self::Empty | Self::TooLong(_) => f.write_str(": unknown address"),
        }
    }
}

impl core::error::Error for Error {}

/// Default SDK address verifier. Applications may install different rules.
///
/// # Errors
///
/// An empty address or one longer than 255 bytes is an unknown address.
pub fn verify_address_format(bytes: &[u8]) -> Result<(), Error> {
    match bytes.len() {
        0 => Err(Error::Empty),
        1..=MAX_ADDRESS_LEN => Ok(()),
        n => Err(Error::TooLong(n)),
    }
}

impl Codec<'_> {
    /// Format an SDK address like `AccAddress.String` and the x/auth
    /// codec's `BytesToString`. Encoding does not run the address
    /// verifier. Length checks apply when decoding.
    ///
    /// # Errors
    /// The configured human-readable prefix must be valid Bech32.
    pub fn encode(self, bytes: &[u8]) -> Result<String, EncodeError> {
        if bytes.is_empty() {
            return Ok(String::new());
        }
        let (Self::Sdk(prefix) | Self::Auth(prefix)) = self;
        convert_and_encode(prefix, bytes)
    }

    /// Decode a Go address using the SDK's default format verifier.
    ///
    /// # Errors
    ///
    /// Reports blank input, encoding, prefix and size errors in SDK order.
    pub fn decode(self, input: &[u8]) -> Result<Vec<u8>, Error> {
        self.decode_with(input, verify_address_format)
    }

    /// Use an application's registered address verifier after checking the prefix.
    ///
    /// # Errors
    ///
    /// Returns a decoding or prefix error before calling the verifier. The
    /// verifier replaces the default length check and supplies its own error.
    pub fn decode_with<E: From<Error>>(
        self,
        input: &[u8],
        verify: impl FnOnce(&[u8]) -> Result<(), E>,
    ) -> Result<Vec<u8>, E> {
        let bytes = self.decode_prefixed(input)?;
        verify(&bytes)?;
        Ok(bytes)
    }

    fn decode_prefixed(self, input: &[u8]) -> Result<Vec<u8>, Error> {
        if core::str::from_utf8(input).is_ok_and(|text| text.trim().is_empty()) {
            return Err(Error::Undefined(
                "empty address string is not allowed".into(),
            ));
        }
        let (prefix, bytes) = decode_and_convert(input).map_err(Error::Undefined)?;
        match self {
            Self::Sdk(expected) if expected != prefix => {
                return Err(Error::Undefined(format!(
                    "invalid Bech32 prefix; expected {expected}, got {prefix}"
                )));
            }
            Self::Auth(expected) if expected != prefix => {
                return Err(Error::Logic(format!(
                    "hrp does not match bech32 prefix: expected '{expected}' got '{prefix}'"
                )));
            }
            _ => {}
        }
        Ok(bytes)
    }
}

/// The SDK `DecodeAndConvert` function. The maximum encoded length is 1023.
///
/// # Errors
///
/// Returns the SDK's wrapped btcutil error, including checksum details.
pub fn decode_and_convert(input: &[u8]) -> Result<(String, Vec<u8>), String> {
    decode_with_limit(input, 1023).map_err(|error| format!("decoding bech32 failed: {error}"))
}

/// The btcutil `DecodeToBase256` function, with the BIP-173 limit of 90.
///
/// # Errors
///
/// Returns the unwrapped btcutil error for a malformed encoding.
pub fn decode_to_base256(input: &[u8]) -> Result<(String, Vec<u8>), String> {
    decode_with_limit(input, 90)
}

const CHARSET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const CHECKSUM: usize = 6;
const DIGITS: [Option<u8>; 256] = {
    let mut table = [None; 256];
    let mut i = 0_u8;
    while (i as usize) < CHARSET.len() {
        table[CHARSET[i as usize] as usize] = Some(i);
        i += 1;
    }
    table
};

fn polymod(values: impl IntoIterator<Item = u8>) -> u32 {
    const GEN: [u32; 5] = [
        0x3b6a_57b2,
        0x2650_8e6d,
        0x1ea1_19fa,
        0x3d42_33dd,
        0x2a14_62b3,
    ];
    let mut check: u32 = 1;
    for value in values {
        let high = check >> 25;
        check = ((check & 0x01ff_ffff) << 5) ^ u32::from(value);
        for (i, generator) in GEN.iter().enumerate() {
            if (high >> i) & 1 == 1 {
                check ^= generator;
            }
        }
    }
    check
}

fn checksum(prefix: &str, digits: &[u8]) -> String {
    let expanded = prefix
        .bytes()
        .map(|c| c >> 5)
        .chain([0])
        .chain(prefix.bytes().map(|c| c & 31));
    let values = expanded.chain(digits.iter().copied()).chain([0; CHECKSUM]);
    let expected = polymod(values) ^ 1;
    (0..CHECKSUM)
        .rev()
        .map(|i| char::from(CHARSET[((expected >> (5 * i)) & 31) as usize]))
        .collect()
}

fn normalized(input: &[u8]) -> Result<Cow<'_, str>, String> {
    let mut lower = false;
    let mut upper = false;
    for &byte in input {
        if !(33..=126).contains(&byte) {
            return Err(format!(
                "invalid character in string: '{}'",
                char::from(byte)
            ));
        }
        lower |= byte.is_ascii_lowercase();
        upper |= byte.is_ascii_uppercase();
        if lower && upper {
            return Err("string not all lowercase or all uppercase".into());
        }
    }
    // The byte scan above accepts printable ASCII only.
    let text = core::str::from_utf8(input).map_err(|e| e.to_string())?;
    Ok(if upper {
        Cow::Owned(text.to_ascii_lowercase())
    } else {
        Cow::Borrowed(text)
    })
}

fn decode_with_limit(input: &[u8], limit: usize) -> Result<(String, Vec<u8>), String> {
    if !(8..=limit).contains(&input.len()) {
        return Err(format!("invalid bech32 string length {}", input.len()));
    }
    let text = normalized(input)?;
    let one = match text.rfind('1') {
        Some(i) if i >= 1 && i + 1 + CHECKSUM <= text.len() => i,
        Some(i) => return Err(format!("invalid separator index {i}")),
        None => return Err("invalid separator index -1".into()),
    };
    let prefix = &text[..one];
    let mut digits = Vec::with_capacity(text.len() - one - 1);
    for byte in text[one + 1..].bytes() {
        let Some(value) = DIGITS[usize::from(byte)] else {
            return Err(format!("invalid character not part of charset: {byte}"));
        };
        digits.push(value);
    }
    digits.truncate(digits.len() - CHECKSUM);
    let expected = checksum(prefix, &digits);
    let actual = &text[text.len() - CHECKSUM..];
    if expected != actual {
        return Err(format!(
            "invalid checksum (expected {expected} got {actual})"
        ));
    }
    Ok((prefix.into(), convert(&digits)?))
}

// ConvertBits(data, 5, 8, false). Only up to four zero bits can remain.
fn convert(digits: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(digits.len() * 5 / 8);
    let mut acc = 0_u16;
    let mut bits = 0_u32;
    for &digit in digits {
        acc = (acc << 5) | u16::from(digit);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits).to_le_bytes()[0]);
        }
    }
    if bits > 4 || acc & ((1 << bits) - 1) != 0 {
        return Err("invalid incomplete group".into());
    }
    Ok(out)
}
