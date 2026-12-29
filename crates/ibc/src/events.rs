//! ICS-04 events emitted by the classic channel keeper.
//!
//! Adapters emit the packet event first, then a message event with
//! `module` set to [`MODULE`]. Wasm reply sorting happens later.

use crate::{Height, IbcGo};
use alloc::{borrow::Cow, string::ToString as _, vec::Vec};

/// Module attribute in the accompanying SDK message event.
pub const MODULE: &str = "ibc_channel";

/// The operation determines the attributes that ibc-go emits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation<'a> {
    /// The channel accepted an outgoing packet.
    Send,
    /// The destination received a packet.
    Receive,
    /// The destination stored an acknowledgement.
    WriteAcknowledgement(&'a [u8]),
    /// The source processed an acknowledgement.
    Acknowledge,
    /// The source processed a timeout.
    Timeout,
}

impl Operation<'_> {
    /// Event type in the receiving SDK event manager.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Send => "send_packet",
            Self::Receive => "recv_packet",
            Self::WriteAcknowledgement(_) => "write_acknowledgement",
            Self::Acknowledge => "acknowledge_packet",
            Self::Timeout => "timeout_packet",
        }
    }
}

/// Borrowed packet and channel values at the point of emission.
#[derive(Clone, Copy, Debug)]
pub struct Packet<'a> {
    /// Source sequence number.
    pub sequence: u64,
    /// Sending port.
    pub source_port: &'a str,
    /// Sending channel.
    pub source_channel: &'a str,
    /// Receiving port.
    pub destination_port: &'a str,
    /// Receiving channel.
    pub destination_channel: &'a str,
    /// Unmodified application packet bytes.
    pub data: &'a [u8],
    /// Remote timeout height or zero.
    pub timeout_height: Height,
    /// Timeout in Unix nanoseconds or zero.
    pub timeout_timestamp: u64,
    /// Protobuf ordering name, for example `ORDER_UNORDERED`.
    pub ordering: &'a str,
    /// First connection hop for this channel.
    pub connection: &'a str,
}

/// The v8 keeper casts arbitrary application bytes directly to Go strings.
/// Adapters retain their choice of representation for non-UTF-8 strings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value<'a> {
    /// An identifier or a formatted value.
    Text(Cow<'a, str>),
    /// Original data or acknowledgement bytes.
    Raw(&'a [u8]),
}

impl Value<'_> {
    /// Bytes seen by the SDK.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Text(value) => value.as_bytes(),
            Self::Raw(bytes) => bytes,
        }
    }
}

impl IbcGo {
    /// Ordered attributes for one channel event. Data is present on send,
    /// receive and acknowledgement writes. The v10 keeper omits the raw
    /// payloads, keeping the hex encodings.
    #[must_use]
    pub fn packet_attributes<'a>(
        self,
        operation: Operation<'a>,
        packet: &Packet<'a>,
    ) -> Vec<(&'static str, Value<'a>)> {
        use Value::{Raw, Text};
        let mut attrs = Vec::with_capacity(14);
        if matches!(
            operation,
            Operation::Send | Operation::Receive | Operation::WriteAcknowledgement(_)
        ) {
            if self == Self::V8 {
                attrs.push(("packet_data", Raw(packet.data)));
            }
            attrs.push(("packet_data_hex", Text(hex::encode(packet.data).into())));
        }
        attrs.extend([
            (
                "packet_timeout_height",
                Text(packet.timeout_height.to_string().into()),
            ),
            (
                "packet_timeout_timestamp",
                Text(packet.timeout_timestamp.to_string().into()),
            ),
            ("packet_sequence", Text(packet.sequence.to_string().into())),
            ("packet_src_port", Text(packet.source_port.into())),
            ("packet_src_channel", Text(packet.source_channel.into())),
            ("packet_dst_port", Text(packet.destination_port.into())),
            (
                "packet_dst_channel",
                Text(packet.destination_channel.into()),
            ),
        ]);
        if let Operation::WriteAcknowledgement(ack) = operation {
            if self == Self::V8 {
                attrs.push(("packet_ack", Raw(ack)));
            }
            attrs.push(("packet_ack_hex", Text(hex::encode(ack).into())));
        }

        let connection = ("connection_id", Text(packet.connection.into()));
        let order = ("packet_channel_ordering", Text(packet.ordering.into()));
        if operation == Operation::Timeout {
            attrs.extend([connection, order]);
        } else {
            attrs.extend([
                order,
                ("packet_connection", Text(packet.connection.into())),
                connection,
            ]);
        }
        attrs
    }
}
