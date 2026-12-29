//! ICS-24 host identifiers and store keys. Key construction assumes validated inputs.

use crate::Height;
use alloc::string::String;
use alloc::{format, vec::Vec};

/// Default upper bound for ICS-24 identifiers other than ports, in bytes.
pub const DEFAULT_MAX_CHARACTER_LENGTH: usize = 64;
/// Default upper bound for port identifiers, in bytes.
pub const DEFAULT_MAX_PORT_CHARACTER_LENGTH: usize = 128;

/// Host validation category. Module-specific sequence formats are checked separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identifier {
    /// Client identifier. Its lower length bound changed in ibc-go v10.
    Client,
    /// Connection identifier.
    Connection,
    /// Channel identifier.
    Channel,
    /// Port identifier, including ports owned by remote contracts.
    Port,
}

/// The first failed ICS-24 check. Callers supply the SDK error envelope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentifierError {
    /// Empty or all whitespace.
    Blank,
    /// Contains the store path separator.
    Separator,
    /// Outside the inclusive byte length bounds.
    Length {
        /// Original byte length before any UTF-8 conversion.
        actual: usize,
        /// Minimum size accepted by the host.
        min: usize,
        /// Maximum size accepted by the host.
        max: usize,
    },
    /// Contains a byte outside the host alphabet.
    Character,
}

impl IdentifierError {
    /// Go's log prefix, with the application's representation of the input.
    #[must_use]
    pub fn log(self, id: &str) -> String {
        match self {
            Self::Blank => String::from("identifier cannot be blank"),
            Self::Separator => format!("identifier {id} cannot contain separator '/'"),
            Self::Length { actual, min, max } => format!(
                "identifier {id} has invalid length: {actual}, must be between {min}-{max} characters"
            ),
            Self::Character => format!(
                "identifier {id} must contain only alphanumeric or the following characters: '.', '_', '+', '-', '#', '[', ']', '<', '>'"
            ),
        }
    }
}

/// The nonempty host alphabet without identifier-specific length limits.
#[must_use]
pub fn is_valid_id(id: &[u8]) -> bool {
    !id.is_empty()
        && id
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b".+_-#[]<>".contains(b))
}

impl crate::IbcGo {
    /// Apply the host's ordered checks to the original Go string bytes.
    ///
    /// # Errors
    ///
    /// Returns the first violation, including separator errors before length errors.
    pub fn validate_identifier(self, kind: Identifier, id: &[u8]) -> Result<(), IdentifierError> {
        let (min, max) = match kind {
            Identifier::Client => (
                match self {
                    Self::V8 => 9,
                    Self::V10 => 4,
                },
                DEFAULT_MAX_CHARACTER_LENGTH,
            ),
            Identifier::Connection => (10, DEFAULT_MAX_CHARACTER_LENGTH),
            Identifier::Channel => (8, DEFAULT_MAX_CHARACTER_LENGTH),
            Identifier::Port => (2, DEFAULT_MAX_PORT_CHARACTER_LENGTH),
        };
        if core::str::from_utf8(id).is_ok_and(|s| s.trim().is_empty()) {
            return Err(IdentifierError::Blank);
        }
        if id.contains(&b'/') {
            return Err(IdentifierError::Separator);
        }
        if !(min..=max).contains(&id.len()) {
            return Err(IdentifierError::Length {
                actual: id.len(),
                min,
                max,
            });
        }
        if !is_valid_id(id) {
            return Err(IdentifierError::Character);
        }
        Ok(())
    }
}

/// `KeyClientStorePrefix`.
pub const KEY_CLIENT_STORE_PREFIX: &str = "clients";
/// `KeyClientState`.
pub const KEY_CLIENT_STATE: &str = "clientState";
/// `KeyConsensusStatePrefix`.
pub const KEY_CONSENSUS_STATE_PREFIX: &str = "consensusStates";
/// ICS-03 connection parameters, including the expected block time.
pub const CONNECTION_PARAMS_KEY: &[u8] = b"connectionParams";

/// `KeyConnectionPrefix`.
pub const KEY_CONNECTION_PREFIX: &str = "connections";
/// `KeyChannelEndPrefix`.
pub const KEY_CHANNEL_END_PREFIX: &str = "channelEnds";
/// `KeyChannelPrefix`.
pub const KEY_CHANNEL_PREFIX: &str = "channels";
/// `KeyPortPrefix`.
pub const KEY_PORT_PREFIX: &str = "ports";
/// `KeySequencePrefix`.
pub const KEY_SEQUENCE_PREFIX: &str = "sequences";
/// `KeyNextSeqSendPrefix`.
pub const KEY_NEXT_SEQ_SEND_PREFIX: &str = "nextSequenceSend";
/// `KeyNextSeqRecvPrefix`.
pub const KEY_NEXT_SEQ_RECV_PREFIX: &str = "nextSequenceRecv";
/// `KeyNextSeqAckPrefix`.
pub const KEY_NEXT_SEQ_ACK_PREFIX: &str = "nextSequenceAck";
/// `KeyPacketCommitmentPrefix`.
pub const KEY_PACKET_COMMITMENT_PREFIX: &str = "commitments";
/// `KeyPacketAckPrefix`.
pub const KEY_PACKET_ACK_PREFIX: &str = "acks";
/// `KeyPacketReceiptPrefix`.
pub const KEY_PACKET_RECEIPT_PREFIX: &str = "receipts";

/// `Height.String()`: `<revision_number>-<revision_height>`.
#[must_use]
pub fn height_string(h: Height) -> String {
    format!("{h}")
}

/// Prefix of a client's isolated store: `clients/<client_id>/`.
#[must_use]
pub fn client_store_prefix(client_id: &str) -> String {
    format!("{KEY_CLIENT_STORE_PREFIX}/{client_id}/")
}

/// `FullClientStateKey`: `clients/<client_id>/clientState`.
#[must_use]
pub fn full_client_state_key(client_id: &str) -> Vec<u8> {
    format!("{KEY_CLIENT_STORE_PREFIX}/{client_id}/{KEY_CLIENT_STATE}").into_bytes()
}

/// `FullConsensusStateKey`: `clients/<client_id>/consensusStates/<height>`.
#[must_use]
pub fn full_consensus_state_key(client_id: &str, height: Height) -> Vec<u8> {
    format!(
        "{KEY_CLIENT_STORE_PREFIX}/{client_id}/{KEY_CONSENSUS_STATE_PREFIX}/{}",
        height_string(height)
    )
    .into_bytes()
}

/// `ClientConnectionsKey`: `clients/<client_id>/connections`.
#[must_use]
pub fn client_connections_key(client_id: &str) -> Vec<u8> {
    format!("{KEY_CLIENT_STORE_PREFIX}/{client_id}/{KEY_CONNECTION_PREFIX}").into_bytes()
}

/// `ConnectionKey`: `connections/<connection_id>`.
#[must_use]
pub fn connection_key(connection_id: &str) -> Vec<u8> {
    format!("{KEY_CONNECTION_PREFIX}/{connection_id}").into_bytes()
}

/// `PortPath`: `ports/<port_id>`.
#[must_use]
pub fn port_path(port_id: &str) -> String {
    format!("{KEY_PORT_PREFIX}/{port_id}")
}

fn channel_path(port_id: &str, channel_id: &str) -> String {
    format!("{KEY_PORT_PREFIX}/{port_id}/{KEY_CHANNEL_PREFIX}/{channel_id}")
}

/// `ChannelKey`: `channelEnds/ports/<port>/channels/<channel>`.
#[must_use]
pub fn channel_key(port_id: &str, channel_id: &str) -> Vec<u8> {
    format!(
        "{KEY_CHANNEL_END_PREFIX}/{}",
        channel_path(port_id, channel_id)
    )
    .into_bytes()
}

/// `ChannelCapabilityPath`: `capabilities/ports/<port>/channels/<channel>`.
#[must_use]
pub fn channel_capability_path(port_id: &str, channel_id: &str) -> String {
    format!("capabilities/{}", channel_path(port_id, channel_id))
}

/// `NextSequenceSendKey`.
#[must_use]
pub fn next_sequence_send_key(port_id: &str, channel_id: &str) -> Vec<u8> {
    format!(
        "{KEY_NEXT_SEQ_SEND_PREFIX}/{}",
        channel_path(port_id, channel_id)
    )
    .into_bytes()
}

/// `RecvStartSequenceKey` marks the first packet after a channel upgrade.
#[must_use]
pub fn recv_start_sequence_key(port_id: &str, channel_id: &str) -> Vec<u8> {
    format!("recvStartSequence/{}", channel_path(port_id, channel_id)).into_bytes()
}

/// `NextSequenceRecvKey`.
#[must_use]
pub fn next_sequence_recv_key(port_id: &str, channel_id: &str) -> Vec<u8> {
    format!(
        "{KEY_NEXT_SEQ_RECV_PREFIX}/{}",
        channel_path(port_id, channel_id)
    )
    .into_bytes()
}

/// `NextSequenceAckKey`.
#[must_use]
pub fn next_sequence_ack_key(port_id: &str, channel_id: &str) -> Vec<u8> {
    format!(
        "{KEY_NEXT_SEQ_ACK_PREFIX}/{}",
        channel_path(port_id, channel_id)
    )
    .into_bytes()
}

/// `PacketCommitmentKey`: `commitments/ports/<p>/channels/<c>/sequences/<n>`.
#[must_use]
pub fn packet_commitment_key(port_id: &str, channel_id: &str, sequence: u64) -> Vec<u8> {
    format!(
        "{KEY_PACKET_COMMITMENT_PREFIX}/{}/{KEY_SEQUENCE_PREFIX}/{sequence}",
        channel_path(port_id, channel_id)
    )
    .into_bytes()
}

/// `PacketAcknowledgementKey`: `acks/ports/<p>/channels/<c>/sequences/<n>`.
#[must_use]
pub fn packet_acknowledgement_key(port_id: &str, channel_id: &str, sequence: u64) -> Vec<u8> {
    format!(
        "{KEY_PACKET_ACK_PREFIX}/{}/{KEY_SEQUENCE_PREFIX}/{sequence}",
        channel_path(port_id, channel_id)
    )
    .into_bytes()
}

/// `PacketReceiptKey`: `receipts/ports/<p>/channels/<c>/sequences/<n>`.
#[must_use]
pub fn packet_receipt_key(port_id: &str, channel_id: &str, sequence: u64) -> Vec<u8> {
    format!(
        "{KEY_PACKET_RECEIPT_PREFIX}/{}/{KEY_SEQUENCE_PREFIX}/{sequence}",
        channel_path(port_id, channel_id)
    )
    .into_bytes()
}
