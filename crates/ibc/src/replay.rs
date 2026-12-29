//! ICS-04 packet replay protection shared by ibc-go v8 and v10.
//!
//! The channel keeper reads the upgrade boundary before the ordering-specific
//! key. Preserve that order for gas, error precedence and cache reads. This
//! step runs after proof verification or from `RecvPacketReCheckTx`.

use crate::host::{next_sequence_recv_key, packet_receipt_key, recv_start_sequence_key};
use alloc::vec;
use alloc::vec::Vec;

/// Channel order stored in the protobuf channel end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// An unrecognized order skips both branches of Go's switch.
    Unspecified,
    /// Record a receipt by packet sequence.
    Unordered,
    /// Advance the next expected packet sequence.
    Ordered,
}

impl From<i32> for Order {
    fn from(value: i32) -> Self {
        match value {
            1 => Self::Unordered,
            2 => Self::Ordered,
            _ => Self::Unspecified,
        }
    }
}

/// A replay check can produce at most one state change.
#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Already received. The keeper emits a duplicate receive event and
    /// returns `ErrNoOpMsg`. The caller controls its event cache.
    Duplicate,
    /// Write these raw bytes to the channel store before dispatch.
    Write {
        /// Receipt or next-receive sequence key.
        key: Vec<u8>,
        /// One-byte receipt or big-endian sequence.
        value: Vec<u8>,
    },
    /// No ordering branch matched. This is distinct from a duplicate.
    Untracked,
}

/// Application adapters retain their SDK codespace and error formatting.
#[derive(Debug, PartialEq, Eq)]
pub enum ReceiveError<E> {
    /// An underlying store read failed.
    Read(E),
    /// A nonempty counter has fewer than eight bytes.
    TruncatedSequence,
    /// Packet predates the channel upgrade (channel code 19).
    PreviousUpgrade,
    /// The ordered channel has no next receive sequence (code 11).
    MissingSequence,
    /// Packet arrived ahead of the expected sequence (code 21).
    OutOfOrder {
        /// The sequence expected by the ordered channel.
        expected: u64,
    },
}

fn counter<E>(value: Option<Vec<u8>>) -> Result<Option<u64>, ReceiveError<E>> {
    let Some(bytes) = value.filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let raw = bytes.first_chunk().ok_or(ReceiveError::TruncatedSequence)?;
    Ok(Some(u64::from_be_bytes(*raw)))
}

/// Check a packet for an already selected destination channel.
/// The reader sees pending writes, including prior packets in the same tx.
///
/// # Errors
/// Returns the first store, counter or channel error without a pending write.
pub fn check_packet<E>(
    port: &str,
    channel: &str,
    sequence: u64,
    order: Order,
    mut read: impl FnMut(&[u8]) -> Result<Option<Vec<u8>>, E>,
) -> Result<Action, ReceiveError<E>> {
    let start = read(&recv_start_sequence_key(port, channel)).map_err(ReceiveError::Read)?;
    if sequence < counter(start)?.unwrap_or_default() {
        return Err(ReceiveError::PreviousUpgrade);
    }
    match order {
        Order::Unordered => {
            let key = packet_receipt_key(port, channel, sequence);
            let bytes = read(&key).map_err(ReceiveError::Read)?;
            if bytes.is_some_and(|v| !v.is_empty()) {
                return Ok(Action::Duplicate);
            }
            Ok(Action::Write {
                key,
                value: vec![1],
            })
        }
        Order::Ordered => {
            let key = next_sequence_recv_key(port, channel);
            let raw = read(&key).map_err(ReceiveError::Read)?;
            let expected = counter(raw)?.ok_or(ReceiveError::MissingSequence)?;
            match sequence.cmp(&expected) {
                core::cmp::Ordering::Less => Ok(Action::Duplicate),
                core::cmp::Ordering::Equal => Ok(Action::Write {
                    key,
                    value: expected.wrapping_add(1).to_be_bytes().to_vec(),
                }),
                core::cmp::Ordering::Greater => Err(ReceiveError::OutOfOrder { expected }),
            }
        }
        Order::Unspecified => Ok(Action::Untracked),
    }
}
