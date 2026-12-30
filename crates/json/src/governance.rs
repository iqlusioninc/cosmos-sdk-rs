//! JSON metadata on v1 governance proposals.

use crate::decode::{Kind, ascii_field_index, parse};
use alloc::string::String;
use cosmos_sdk_version::SdkVersion;

const FIELDS: [&str; 6] = [
    "title",
    "authors",
    "summary",
    "details",
    "proposal_forum_url",
    "vote_option_context",
];

/// Decode the Go `ProposalMetadata` struct. Only a successful unmarshal
/// exposes a title and summary. Even fields the caller ignores can fail
/// decoding. The v0.46 struct has a string author field, later SDKs use
/// an array of strings.
#[must_use]
pub fn metadata_title_summary(sdk: SdkVersion, raw: &[u8]) -> Option<(String, String)> {
    let value = parse(raw).ok()?;
    let members = match &value.kind {
        Kind::Null => return Some((String::new(), String::new())),
        Kind::Object(members) => members,
        _ => return None,
    };
    let mut title = "";
    let mut summary = "";
    for (name, member) in members {
        let Some(index) = ascii_field_index(name, FIELDS) else {
            continue;
        };
        match (FIELDS[index], &member.kind) {
            (_, Kind::Null) => {}
            ("title", Kind::String(text)) => title = text,
            ("summary", Kind::String(text)) => summary = text,
            ("authors", kind) if sdk.has_proposal_text() => {
                let Kind::Array(items) = kind else {
                    return None;
                };
                if !items
                    .iter()
                    .all(|v| matches!(v.kind, Kind::Null | Kind::String(_)))
                {
                    return None;
                }
            }
            (_, Kind::String(_)) => {}
            _ => return None,
        }
    }
    Some((String::from(title), String::from(summary)))
}

/// First metadata error from `MsgSubmitProposal`. Mismatches carry the
/// decoded field so an adapter can reproduce the keeper's diagnostic.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MetadataError {
    /// Neither metadata nor messages were supplied.
    NoMessages,
    /// Decoded title differs from the proposal title.
    Title(String),
    /// Decoded summary differs from the proposal summary.
    Summary(String),
}

/// Check metadata after the proposer's address. Go accepts opaque metadata
/// when decoding fails. SDK v0.46 has no separate proposal title or summary.
/// The application checks its configured byte limits later in the keeper.
///
/// # Errors
///
/// Returns the first missing-content or mismatched-text error.
pub fn check_metadata(
    sdk: SdkVersion,
    has_messages: bool,
    raw: &[u8],
    title: &[u8],
    summary: &[u8],
) -> Result<(), MetadataError> {
    if !has_messages && raw.is_empty() {
        return Err(MetadataError::NoMessages);
    }
    if !raw.is_empty()
        && sdk.has_proposal_text()
        && let Some((actual_title, actual_summary)) = metadata_title_summary(sdk, raw)
    {
        if actual_title.as_bytes() != title {
            return Err(MetadataError::Title(actual_title));
        }
        if actual_summary.as_bytes() != summary {
            return Err(MetadataError::Summary(actual_summary));
        }
    }
    Ok(())
}
