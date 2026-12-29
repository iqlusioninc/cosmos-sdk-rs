//! ICS-02 revisions parsed from the chain ID. A revision suffix uses a
//! different grammar from both heights and keeper-issued client IDs.

use crate::IbcGo;
use alloc::{format, string::String};
use core::fmt;

/// The suffix has the expected syntax but exceeds the revision number range.
/// The Go keeper panics here. Adapters decide how to report that outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevisionOverflow<'a>(&'a str);

impl fmt::Display for RevisionOverflow<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "regex allowed non-number value as last split element for chainID: {}",
            self.0
        )
    }
}

// Go matches a nonempty prefix without LF or a trailing hyphen, then a
// positive decimal suffix without leading zeroes. There is no digit cap.
fn split_revision(id: &str) -> Option<(&str, &str)> {
    let (head, revision) = id.rsplit_once('-')?;
    let (first, rest) = revision.as_bytes().split_first()?;
    (!head.is_empty()
        && !head.ends_with('-')
        && !head.contains('\n')
        && (b'1'..=b'9').contains(first)
        && rest.iter().all(u8::is_ascii_digit))
    .then_some((head, revision))
}

/// Test the revision grammar without checking the value fits in a u64.
#[must_use]
pub fn is_revision_format(id: &str) -> bool {
    split_revision(id).is_some()
}

/// Return the revision from a chain ID, or zero when its format has no
/// recognized revision.
///
/// # Errors
/// Returns [`RevisionOverflow`] for a matching suffix above `u64::MAX`.
pub fn parse_chain_id(id: &str) -> Result<u64, RevisionOverflow<'_>> {
    let Some((_, revision)) = split_revision(id) else {
        return Ok(0);
    };
    revision.parse().map_err(|_| RevisionOverflow(id))
}

impl IbcGo {
    /// Replace an existing revision, returning `None` for chain IDs without
    /// a revision suffix. ibc-go v8 formats through a 64-bit signed Go int.
    /// v10 formats the full unsigned revision. Neither parses the old value.
    #[must_use]
    pub fn set_revision_number(self, id: &str, revision: u64) -> Option<String> {
        let (head, _) = split_revision(id)?;
        Some(match self {
            Self::V8 => {
                let signed = i64::from_ne_bytes(revision.to_ne_bytes());
                format!("{head}-{signed}")
            }
            Self::V10 => format!("{head}-{revision}"),
        })
    }
}
