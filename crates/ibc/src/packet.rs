//! ICS-04 classic packet commitments and timeouts.

use crate::host::{Identifier, IdentifierError};
use crate::{Height, IbcGo};
use sha2::{Digest as _, Sha256};

/// Maximum size of the classic packet data in ibc-go v10.
pub const MAX_DATA_BYTES_V10: usize = 262_144;

/// Inputs to classic packet validation. The keeper checks the data length
/// without inspecting or copying its bytes.
#[derive(Clone, Copy, Debug)]
pub struct BasicPacket<'a> {
    /// Local or remote source port in its original byte encoding.
    pub source_port: &'a [u8],
    /// Destination port.
    pub destination_port: &'a [u8],
    /// Source channel.
    pub source_channel: &'a [u8],
    /// Destination channel.
    pub destination_channel: &'a [u8],
    /// Sequence assigned by the source channel.
    pub sequence: u64,
    /// Absent heights map to the all-zero height.
    pub timeout_height: Height,
    /// Timeout as Unix nanoseconds, zero to disable.
    pub timeout_timestamp: u64,
    /// Number of bytes in the packet data.
    pub data_len: usize,
}

/// First validation failure. The application supplies the SDK error envelope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacketError<'a> {
    /// Host code 2. Retain the input for the application's Go string codec.
    Identifier {
        /// Error context added by the channel module.
        field: &'static str,
        /// Original identifier bytes.
        id: &'a [u8],
        /// Underlying ICS-24 rejection.
        reason: IdentifierError,
    },
    /// Channel code 13 with the given log prefix.
    Invalid(&'static str),
}

impl IbcGo {
    /// Validate a classic packet before the channel keeper sees it.
    ///
    /// # Errors
    /// Returns the first host or packet error in the order of
    /// `Packet.ValidateBasic`, including the payload limit in v10.
    pub fn validate_packet(self, p: BasicPacket<'_>) -> Result<(), PacketError<'_>> {
        use Identifier::{Channel, Port};
        for (kind, id, field) in [
            (Port, p.source_port, "invalid source port ID"),
            (Port, p.destination_port, "invalid destination port ID"),
            (Channel, p.source_channel, "invalid source channel ID"),
            (
                Channel,
                p.destination_channel,
                "invalid destination channel ID",
            ),
        ] {
            self.validate_identifier(kind, id)
                .map_err(|reason| PacketError::Identifier { field, id, reason })?;
        }
        if p.sequence == 0 {
            return Err(PacketError::Invalid("packet sequence cannot be 0"));
        }
        if p.timeout_height.is_zero() && p.timeout_timestamp == 0 {
            return Err(PacketError::Invalid(
                "packet timeout height and packet timeout timestamp cannot both be 0",
            ));
        }
        if p.data_len == 0 {
            return Err(PacketError::Invalid("packet data bytes cannot be empty"));
        }
        if self == Self::V10 && p.data_len > MAX_DATA_BYTES_V10 {
            return Err(PacketError::Invalid(
                "packet data bytes cannot exceed 262144 bytes",
            ));
        }
        Ok(())
    }
}

/// A packet expires at either nonzero timeout, including equality.
#[must_use]
pub fn timeout_elapsed(
    timeout_height: Height,
    timeout_timestamp: u64,
    height: Height,
    timestamp: u64,
) -> bool {
    let by_height = !timeout_height.is_zero() && height >= timeout_height;
    let by_time = timeout_timestamp != 0 && timestamp >= timeout_timestamp;
    by_height || by_time
}

/// Commit to the timeout timestamp, revision, height and digest of the exact
/// packet bytes in that order. Pass a zero height for an absent timeout.
#[must_use]
pub fn commit_packet(timeout_timestamp: u64, timeout: Height, data: &[u8]) -> [u8; 32] {
    let mut commitment = Sha256::new();
    commitment.update(timeout_timestamp.to_be_bytes());
    commitment.update(timeout.revision_number.to_be_bytes());
    commitment.update(timeout.revision_height.to_be_bytes());
    commitment.update(Sha256::digest(data));
    commitment.finalize().into()
}

/// Commit to the exact acknowledgement bytes.
#[must_use]
pub fn commit_acknowledgement(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}
