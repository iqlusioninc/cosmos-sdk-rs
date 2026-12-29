//! Field policy for the SDK's protobuf transaction decoder.
//!
//! The Go descriptor takes precedence over the noncritical bit. Applications
//! with a registry can use [`UnknownFields::observe`] from their own walk.
//! [`UnknownFields::body_fields`] is a flat adapter for strict decoders.

use alloc::{borrow::Cow, vec::Vec};

use cosmos_sdk_version::SdkVersion;
use prost::DecodeError;
use prost::encoding::{DecodeContext, WireType, decode_key, skip_field};

/// Accumulates the flag returned by Go's `unknownproto.RejectUnknownFields`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnknownFields {
    allow_noncritical: bool,
    seen: bool,
}

impl UnknownFields {
    /// Use `false` for strict envelopes and authentication records.
    #[must_use]
    pub const fn new(allow_noncritical: bool) -> Self {
        Self {
            allow_noncritical,
            seen: false,
        }
    }

    /// Record an unknown tag and return whether the decoder may skip it.
    /// Call this only after looking up a valid tag in the active descriptor.
    /// Strict mode still reports seeing a noncritical field on failure.
    #[must_use]
    pub fn observe(&mut self, tag: i64) -> bool {
        let noncritical = tag & (1 << 10) != 0;
        self.seen |= noncritical;
        noncritical && self.allow_noncritical
    }

    /// Whether any unknown noncritical field has been encountered.
    #[must_use]
    pub const fn seen(&self) -> bool {
        self.seen
    }

    /// Preserve known top-level `TxBody` fields verbatim, in wire order.
    /// Borrow the entire input if there is nothing to skip. Direct signing
    /// always uses the *original* bytes. A legacy Amino adapter must also
    /// check [`Self::seen`] before forming its sign document.
    ///
    /// Only the outer field framing is inspected. The application still
    /// validates the known fields, their nested messages and extensions.
    ///
    /// # Errors
    ///
    /// Fails on a forbidden field, invalid framing, an unexpected wire
    /// type or a group. The flat reader never descends into groups.
    pub fn body_fields<'a>(
        &mut self,
        sdk: SdkVersion,
        input: &'a [u8],
    ) -> Result<Cow<'a, [u8]>, DecodeError> {
        let mut rest = input;
        let mut kept: Option<Vec<u8>> = None;
        let mut start = 0;
        while !rest.is_empty() {
            let before = input.len() - rest.len();
            let (tag, wire) = decode_key(&mut rest)?;
            let known = match body_wire(sdk, tag) {
                Some(expected) if expected == wire => true,
                Some(_) => return Err(DecodeError::new("wrong TxBody wire type")),
                None if self.observe(i64::from(tag)) => false,
                None => return Err(DecodeError::new("unknown TxBody field")),
            };
            if matches!(wire, WireType::StartGroup | WireType::EndGroup) {
                return Err(DecodeError::new("unsupported TxBody group"));
            }
            skip_field(wire, tag, &mut rest, DecodeContext::default())?;
            if !known {
                kept.get_or_insert_with(Vec::new)
                    .extend_from_slice(&input[start..before]);
                start = input.len() - rest.len();
            }
        }
        let Some(mut bytes) = kept else {
            return Ok(Cow::Borrowed(input));
        };
        bytes.extend_from_slice(&input[start..]);
        Ok(Cow::Owned(bytes))
    }
}

fn body_wire(sdk: SdkVersion, tag: u32) -> Option<WireType> {
    use WireType::{LengthDelimited, Varint};
    match tag {
        // Both extension lists are known, even though bit 11 is set on 2047.
        1 | 2 | 1023 | 2047 => Some(LengthDelimited),
        3 => Some(Varint),
        4 | 5 => match sdk {
            SdkVersion::Celestia(_) | SdkVersion::OsmosisV0_50_14V30 => None,
            SdkVersion::UpstreamV0_53_9 if tag == 4 => Some(Varint),
            SdkVersion::UpstreamV0_53_9 => Some(LengthDelimited),
        },
        _ => None,
    }
}
