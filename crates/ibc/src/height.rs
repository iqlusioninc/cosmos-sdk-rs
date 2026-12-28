//! Host heights used by classic IBC client state and processing metadata.

use core::{fmt, str::FromStr};

/// An ICS-02 height, compared by revision number and then revision height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Height {
    /// Chain revision number.
    pub revision_number: u64,
    /// Block height within the revision.
    pub revision_height: u64,
}

impl Height {
    /// Create a height using both protobuf fields, including zero values.
    #[must_use]
    pub const fn new(revision_number: u64, revision_height: u64) -> Self {
        Self {
            revision_number,
            revision_height,
        }
    }

    /// Whether both fields are zero. A zero timeout height disables the height check.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.revision_number == 0 && self.revision_height == 0
    }
}

impl fmt::Display for Height {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.revision_number, self.revision_height)
    }
}

/// Which part of an ICS-02 height failed to parse.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeightError {
    /// The input does not contain exactly one hyphen.
    Format,
    /// The chain revision is not an unsigned decimal u64.
    RevisionNumber,
    /// The height within the revision is not an unsigned decimal u64.
    RevisionHeight,
}

impl fmt::Display for HeightError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Format => "expected height string format: {revision}-{height}",
            Self::RevisionNumber => "invalid revision number",
            Self::RevisionHeight => "invalid revision height",
        })
    }
}

impl core::error::Error for HeightError {}

impl FromStr for Height {
    type Err = HeightError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // ParseUint with base 10 accepts leading zeros but rejects a plus sign.
        fn decimal(s: &str) -> Option<u64> {
            if !s.as_bytes().first()?.is_ascii_digit() {
                return None;
            }
            s.parse().ok()
        }

        let (revision, height) = s.split_once('-').ok_or(HeightError::Format)?;
        if height.contains('-') {
            return Err(HeightError::Format);
        }
        Ok(Self::new(
            decimal(revision).ok_or(HeightError::RevisionNumber)?,
            decimal(height).ok_or(HeightError::RevisionHeight)?,
        ))
    }
}
