//! ICS-20 receipt and refund denominations in the two keeper releases.

use alloc::{format, string::String};

use super::{Trace, strip_source_prefix};
use crate::IbcGo;

/// Bank operation for a receipt or a refund.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiveAction {
    /// Credit new vouchers and increase their local supply.
    Mint,
    /// Send existing tokens from the destination channel's escrow account.
    Unescrow,
}

/// The local denomination to credit on receipt or refund.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedDenom {
    /// How the local chain should credit the amount.
    pub action: ReceiveAction,
    /// The local trace, with no trailing slash.
    pub path: String,
    /// Base denomination, including any embedded slashes.
    pub base: String,
}

impl ReceivedDenom {
    /// Inspect the local path without parsing the wire denomination again.
    #[must_use]
    pub fn trace(&self) -> Trace<'_> {
        Trace {
            path: &self.path,
            base: &self.base,
        }
    }

    /// Local bank name. A return can still be a voucher for an earlier hop.
    #[must_use]
    pub fn bank_denom(&self) -> String {
        self.trace().bank_denom()
    }
}

impl IbcGo {
    // v8 checks the literal prefix. v10 matches the first recognized hop.
    pub(crate) fn was_escrowed(self, source: (&str, &str), raw: &str, trace: Trace<'_>) -> bool {
        match self {
            Self::V8 => super::sender_chain_is_source(source.0, source.1, raw),
            Self::V10 => trace.hops().next() != Some(source),
        }
    }

    /// Restore the sender's local denomination on timeout or error acknowledgement.
    ///
    /// Pass the original packet's source port, source channel and wire denomination.
    /// Refunds reverse the outgoing movement and keep every hop. The caller
    /// verifies the packet and invokes its bank keeper for the returned action.
    #[must_use]
    pub fn refund_denom(self, source: (&str, &str), raw: &str) -> ReceivedDenom {
        let trace = self.parse_denom(raw);
        let escrowed = self.was_escrowed(source, raw, trace);
        ReceivedDenom {
            action: if escrowed {
                ReceiveAction::Unescrow
            } else {
                ReceiveAction::Mint
            },
            path: trace.path.into(),
            base: trace.base.into(),
        }
    }

    /// Convert the wire denomination for a received classic transfer.
    ///
    /// Supply the source and destination (port, channel) pairs from the
    /// packet. The caller validates identifiers, the transfer data and
    /// receiver, and applies the bank writes for the selected action.
    #[must_use]
    pub fn receive_denom(
        self,
        source: (&str, &str),
        destination: (&str, &str),
        raw: &str,
    ) -> ReceivedDenom {
        match self {
            Self::V8 => {
                // v8 changes the string before parsing. Removing the
                // prefix can change whether the last pair is a hop.
                let (port, channel) = source;
                let local;
                let (action, value) = if let Some(rest) = strip_source_prefix(port, channel, raw) {
                    (ReceiveAction::Unescrow, rest)
                } else {
                    let (port, channel) = destination;
                    local = format!("{port}/{channel}/{raw}");
                    (ReceiveAction::Mint, local.as_str())
                };
                let trace = self.parse_denom(value);
                ReceivedDenom {
                    action,
                    path: trace.path.into(),
                    base: trace.base.into(),
                }
            }
            Self::V10 => {
                // v10 decodes the packet into a structured denomination
                // first. Never reinterpret its base after editing the path.
                let trace = self.parse_denom(raw);
                let (action, path) = if trace.hops().next() == Some(source) {
                    let rest = trace.path.splitn(3, '/').nth(2).unwrap_or_default();
                    (ReceiveAction::Unescrow, rest.into())
                } else {
                    let (port, channel) = destination;
                    let mut path = format!("{port}/{channel}");
                    if !trace.path.is_empty() {
                        path.push('/');
                        path.push_str(trace.path);
                    }
                    (ReceiveAction::Mint, path)
                };
                ReceivedDenom {
                    action,
                    path,
                    base: trace.base.into(),
                }
            }
        }
    }
}
