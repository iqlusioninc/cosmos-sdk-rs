//! The fields passed to the transfer keeper and saved after a successful send.

use alloc::{
    string::{String, ToString},
    vec::Vec,
};

use super::{
    ForwardMetadata, Middleware, refund_packet_key, remaining_after_retry, timeout_timestamp,
};
use crate::{
    Height, IbcGo,
    events::Packet,
    wire::{field, number},
};

/// The outgoing `MsgTransfer`. The adapter supplies its own bank coin and
/// memo representation, so constructing the message does not copy either.
#[derive(Debug, PartialEq, Eq)]
pub struct ForwardTransfer<'a, T, M> {
    /// Local end of the outgoing route.
    pub port: &'a str,
    /// Local channel on the next leg.
    pub channel: &'a str,
    /// Coin after the incoming transfer resolved its denomination.
    pub token: T,
    /// Intermediate account holding the received funds.
    pub sender: &'a str,
    /// Account on the next hop.
    pub receiver: &'a str,
    /// Forwarded transfers always use a zero height.
    pub timeout_height: Height,
    /// Absolute Unix timestamp in nanoseconds.
    pub timeout_timestamp: u64,
    /// The selected middleware's encoding of the next memo.
    pub memo: Option<&'a M>,
}

impl Middleware {
    /// Build the transfer after the receive keeper has credited the
    /// intermediate account. Supply the resolved timeout duration.
    ///
    /// # Errors
    ///
    /// v10 rejects nonrefundable packets before inspecting the next memo.
    /// Then surface any deferred marshal error from the metadata decoder.
    pub fn forward_transfer<'a, T, M>(
        self,
        metadata: &'a ForwardMetadata<M>,
        token: T,
        sender: &'a str,
        block_time_ns: i128,
        timeout_ns: i64,
        nonrefundable: bool,
    ) -> Result<ForwardTransfer<'a, T, M>, &'a str> {
        if nonrefundable && self.host == IbcGo::V10 {
            return Err("unsupported feature: nonrefundable");
        }
        let memo = metadata
            .next
            .as_ref()
            .map(Result::as_ref)
            .transpose()
            .map_err(String::as_str)?;
        Ok(ForwardTransfer {
            port: &metadata.port,
            channel: &metadata.channel,
            token,
            sender,
            receiver: &metadata.receiver,
            timeout_height: Height::default(),
            timeout_timestamp: timeout_timestamp(block_time_ns, timeout_ns),
            memo,
        })
    }
}

impl<M> ForwardMetadata<M> {
    /// Send and then persist the original or retried packet using the
    /// sequence assigned by the transfer keeper.
    ///
    /// # Errors
    ///
    /// A failed send never calls the record writer. The caller discards
    /// the message cache if either operation fails.
    pub fn send_then_record<S: ?Sized, E>(
        &self,
        state: &mut S,
        send: impl FnOnce(&mut S) -> Result<u64, E>,
        record: impl FnOnce(&mut S, Vec<u8>) -> Result<(), E>,
    ) -> Result<(), E> {
        let sequence = send(state)?;
        record(
            state,
            refund_packet_key(&self.channel, &self.port, sequence),
        )
    }
}

/// A borrowed view of the original packet while a later hop is outstanding.
#[derive(Clone, Copy, Debug)]
pub struct InFlight<'a> {
    packet: Packet<'a>,
    original_sender: &'a str,
    timeout_ns: u64,
    retries_remaining: i32,
    nonrefundable: bool,
}

impl<'a> InFlight<'a> {
    /// Borrow the unmodified packet before substituting the forwarding account.
    #[must_use]
    pub fn from_packet(
        packet: Packet<'a>,
        original_sender: &'a str,
        timeout_ns: u64,
        retries: u8,
        nonrefundable: bool,
    ) -> Self {
        Self {
            packet,
            original_sender,
            timeout_ns,
            retries_remaining: i32::from(retries),
            nonrefundable,
        }
    }

    /// Compute the next record. Persist it only after a successful send.
    ///
    /// # Errors
    ///
    /// Return the keeper's exhaustion error without changing the old record.
    pub fn retry(self) -> Result<Self, String> {
        let retries_remaining = remaining_after_retry(
            self.retries_remaining,
            self.packet.destination_channel,
            self.packet.destination_port,
        )?;
        Ok(Self {
            retries_remaining,
            ..self
        })
    }

    /// Encode the keeper's `InFlightPacket` protobuf directly from the
    /// borrowed packet. Refund identifiers are the original destination.
    #[must_use]
    pub fn encode_to_vec(self) -> Vec<u8> {
        let p = self.packet;
        let mut out = Vec::new();
        field(1, self.original_sender.as_bytes(), &mut out);
        field(2, p.destination_channel.as_bytes(), &mut out);
        field(3, p.destination_port.as_bytes(), &mut out);
        field(4, p.source_channel.as_bytes(), &mut out);
        field(5, p.source_port.as_bytes(), &mut out);
        number(6, p.timeout_timestamp, &mut out);
        field(7, p.timeout_height.to_string().as_bytes(), &mut out);
        // Reserve the packet and up to five one-byte tags with ten-byte
        // varints so trailing fields need not reallocate the payload.
        out.reserve(p.data.len().saturating_add(55));
        field(8, p.data, &mut out);
        number(9, p.sequence, &mut out);
        number(
            10,
            i64::from(self.retries_remaining).cast_unsigned(),
            &mut out,
        );
        number(11, self.timeout_ns, &mut out);
        number(12, u64::from(self.nonrefundable), &mut out);
        out
    }
}
