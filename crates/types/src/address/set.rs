//! Immutable address lists for keeper policies. The application owns the
//! list, chain prefix, activation rules and any exceptions.

use alloc::vec::Vec;
use core::fmt;

/// A set of decoded addresses. Two fixed-width arrays allow binary search
/// without a heap allocation per stored account.
pub struct AddressSet {
    short: Vec<[u8; 20]>,
    long: Vec<[u8; 32]>,
}

/// An embedded list could not be loaded in full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListError {
    /// The application codec rejected an entry, or it decoded to a length
    /// other than 20 or 32 bytes. The line number is one-based.
    Invalid(usize),
    /// At least two entries decode to the same address.
    Duplicate,
    /// The list contains only comments and whitespace.
    Empty,
}

impl fmt::Display for ListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(line) => write!(f, "invalid address on line {line}"),
            Self::Duplicate => f.write_str("duplicate address in list"),
            Self::Empty => f.write_str("empty address list"),
        }
    }
}

impl core::error::Error for ListError {}

fn sorted<const N: usize>(mut entries: Vec<[u8; N]>) -> Result<Vec<[u8; N]>, ListError> {
    entries.sort_unstable();
    if entries.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(ListError::Duplicate);
    }
    entries.shrink_to_fit();
    Ok(entries)
}

impl AddressSet {
    /// Decode an embedded, nonempty list with one address per line.
    /// Whitespace, blank lines and full-line `#` comments are ignored.
    /// Use the application codec to check the prefix and any stricter
    /// address length requirements.
    ///
    /// # Errors
    ///
    /// Rejects the entire list on an invalid entry, duplicate or empty input.
    pub fn parse(
        text: &str,
        mut decode: impl FnMut(&str) -> Option<Vec<u8>>,
    ) -> Result<Self, ListError> {
        let mut short = Vec::new();
        let mut long = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let invalid = ListError::Invalid(i + 1);
            let address = decode(line).ok_or(invalid)?;
            match address.len() {
                20 => short.push(address.try_into().map_err(|_| invalid)?),
                32 => long.push(address.try_into().map_err(|_| invalid)?),
                _ => return Err(invalid),
            }
        }
        if short.is_empty() && long.is_empty() {
            return Err(ListError::Empty);
        }
        Ok(Self {
            short: sorted(short)?,
            long: sorted(long)?,
        })
    }

    /// Number of distinct entries across both address lengths.
    #[must_use]
    pub fn len(&self) -> usize {
        self.short.len() + self.long.len()
    }

    /// Whether there are no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.short.is_empty() && self.long.is_empty()
    }

    /// Compare the entire decoded address, including its length.
    #[must_use]
    pub fn contains(&self, address: &[u8]) -> bool {
        match address.len() {
            20 => self
                .short
                .binary_search_by(|a| a.as_slice().cmp(address))
                .is_ok(),
            32 => self
                .long
                .binary_search_by(|a| a.as_slice().cmp(address))
                .is_ok(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn membership_checks_all_bytes_and_keeps_the_two_widths_distinct() -> Result<(), ListError> {
        let set = AddressSet::parse(" # header\r\n 9 \r\n\n1\n7\nlong\n", |line| {
            if line == "long" {
                Some(vec![2; 32])
            } else {
                Some(vec![line.parse().ok()?; 20])
            }
        })?;
        assert_eq!(set.len(), 4);
        assert!(!set.is_empty());
        for n in 0..=255 {
            assert_eq!(set.contains(&[n; 20]), matches!(n, 1 | 7 | 9));
            assert_eq!(set.contains(&[n; 32]), n == 2);
        }
        assert!(!set.contains(&[9; 19]));
        assert!(!set.contains(&[2; 33]));
        Ok(())
    }

    #[test]
    fn invalid_data_never_produces_a_partial_set() {
        let decode = |line: &str| Some(vec![line.parse::<u8>().ok()?; 20]);
        assert_eq!(
            AddressSet::parse("1\n# comment\nbad", decode).err(),
            Some(ListError::Invalid(3))
        );
        assert_eq!(
            AddressSet::parse("1\n7\n01", decode).err(),
            Some(ListError::Duplicate)
        );
        assert_eq!(
            AddressSet::parse("# header\n  ", decode).err(),
            Some(ListError::Empty)
        );
        for size in [0, 19, 21, 31, 33] {
            assert_eq!(
                AddressSet::parse("x", |_| Some(vec![0; size])).err(),
                Some(ListError::Invalid(1))
            );
        }
    }
}
