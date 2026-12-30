//! Receive decisions made before a packet-forward keeper moves funds.

use alloc::{format, string::String, vec::Vec};
use cosmos_sdk_json::decode::{check_valid, parse};

use super::{ForwardMetadata, MemoRules, PacketForwardVersion, forward_field};
use crate::{
    IbcGo, IbcVersion,
    host::{Identifier, IdentifierError},
    transfer::MAX_MEMO_BYTES,
};

/// A packet-forward release and its linked IBC host. Both affect error
/// acknowledgements, even when they accept the same identifiers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Middleware {
    receive: ReceiveRules,
}

/// Memo validation and error acknowledgement encoding, independent of
/// the keeper that handles transfers, retries and refunds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReceiveRules {
    rules: MemoRules,
    codec: IbcGo,
    release: IbcVersion,
}

/// Decision made by the middleware before invoking the transfer handler.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Receive {
    /// Delegate to the underlying transfer application.
    NotForward,
    /// Metadata error for the acknowledgement or the fork's error event.
    Error(String),
    /// Upstream dereferences a nil pointer. The host handles recovery.
    NilForwardPanic,
    /// Ready for the keeper. Marshaling the next memo can still fail.
    Forward(ForwardMetadata),
}

/// First route validation failure in keeper order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationError {
    /// Receiver must be nonempty.
    EmptyReceiver,
    /// The port failed 24-host validation.
    Port(IdentifierError),
    /// The channel failed 24-host validation.
    Channel(IdentifierError),
    /// The fork requires an embedded JSON document.
    Next,
}

impl Middleware {
    /// Select the keeper from the executing application's effective module
    /// replacements. Absent middleware, the legacy v6 driver and unsupported
    /// host pairs have no adapter here.
    #[must_use]
    pub const fn for_modules(modules: cosmos_sdk_version::ModuleVersions) -> Option<Self> {
        let Some(middleware) = modules.packet_forward else {
            return None;
        };
        Self::for_releases(middleware, modules.ibc)
    }

    /// Resolve only combinations compared with the Go module graphs.
    #[must_use]
    pub const fn for_releases(middleware: PacketForwardVersion, ibc: IbcVersion) -> Option<Self> {
        use IbcVersion::{
            CelestiaV8_7_2, CelestiaV8_7_3, CelestiaV8_8_0, UpstreamV8_7_0, UpstreamV8_8_0,
            UpstreamV10_7_0,
        };
        use PacketForwardVersion::{CelestiaV8_2_1, UpstreamV8_2_0, UpstreamV10_6_0};
        let host = match (middleware, ibc) {
            (UpstreamV8_2_0, UpstreamV8_7_0 | CelestiaV8_7_2 | UpstreamV8_8_0)
            | (CelestiaV8_2_1, CelestiaV8_7_3 | CelestiaV8_8_0) => IbcGo::V8,
            (UpstreamV10_6_0, UpstreamV10_7_0) => IbcGo::V10,
            _ => return None,
        };
        let Some(rules) = MemoRules::for_release(middleware) else {
            return None;
        };
        Some(Self {
            receive: ReceiveRules {
                rules,
                codec: host,
                release: ibc,
            },
        })
    }

    pub(super) const fn host(self) -> IbcGo {
        self.receive.codec
    }

    /// The memo rules of this keeper, also used on timeout.
    #[must_use]
    pub const fn rules(self) -> MemoRules {
        self.receive.rules
    }

    /// Receive rules for this keeper's exact middleware and IBC pair.
    #[must_use]
    pub const fn receive_rules(self) -> ReceiveRules {
        self.receive
    }

    /// Classify, decode and validate the original memo.
    #[must_use]
    pub fn on_recv(self, source: &[u8]) -> Receive {
        self.receive.on_recv(source)
    }

    /// Encode this keeper's error acknowledgement for a classic channel.
    #[must_use]
    pub fn error_acknowledgement(self, cause: &[u8]) -> Vec<u8> {
        self.receive.error_acknowledgement(cause)
    }

    /// Check the receiver, port, channel and optional next memo in order.
    ///
    /// # Errors
    /// Returns the first failure reported by the linked middleware.
    pub fn validate_route(
        self,
        receiver: &[u8],
        port: &[u8],
        channel: &[u8],
        next: Option<&[u8]>,
    ) -> Result<(), ValidationError> {
        self.receive.validate_route(receiver, port, channel, next)
    }

    /// Render a route failure with the linked IBC host's source location.
    #[must_use]
    pub fn validation_message(self, error: ValidationError, port: &str, channel: &str) -> String {
        self.receive.validation_message(error, port, channel)
    }
}

impl ReceiveRules {
    /// Resolve the receiving side only. Celestia's v6 driver has its own
    /// transfer and refund keepers. The application decides when to run it.
    #[must_use]
    pub const fn for_modules(modules: cosmos_sdk_version::ModuleVersions) -> Option<Self> {
        if let (Some(PacketForwardVersion::UpstreamV6_1_2), IbcVersion::CelestiaV6_3_0) =
            (modules.packet_forward, modules.ibc)
        {
            // v6 and v8 use the same port/channel checks and sorted JSON
            // encoding. The module location in the error comes from v6.
            return Some(Self {
                rules: MemoRules::Upstream,
                codec: IbcGo::V8,
                release: modules.ibc,
            });
        }
        match Middleware::for_modules(modules) {
            Some(keeper) => Some(keeper.receive_rules()),
            None => None,
        }
    }

    /// Encode the middleware's own rejection for a classic channel.
    /// An outer application wrapper can replace these bytes before commit.
    #[must_use]
    pub fn error_acknowledgement(self, cause: &[u8]) -> Vec<u8> {
        let message = self.rules.error_message(cause);
        crate::acknowledgement::Response::Error(&message).acknowledgement(self.codec)
    }

    /// Validate the original Go bytes, including any embedded next memo.
    ///
    /// # Errors
    /// Returns the first receiver, port, channel or next-hop error.
    pub fn validate_route(
        self,
        receiver: &[u8],
        port: &[u8],
        channel: &[u8],
        next: Option<&[u8]>,
    ) -> Result<(), ValidationError> {
        if receiver.is_empty() {
            return Err(ValidationError::EmptyReceiver);
        }
        self.codec
            .validate_identifier(Identifier::Port, port)
            .map_err(ValidationError::Port)?;
        self.codec
            .validate_identifier(Identifier::Channel, channel)
            .map_err(ValidationError::Channel)?;
        if self.rules == MemoRules::Fork && next.is_some_and(|memo| check_valid(memo).is_err()) {
            return Err(ValidationError::Next);
        }
        Ok(())
    }

    /// Render the original error using the application's string representation.
    /// Go's wrapped host errors include a module cache source location.
    #[must_use]
    pub fn validation_message(self, error: ValidationError, port: &str, channel: &str) -> String {
        let (id, reason) = match error {
            ValidationError::EmptyReceiver => {
                return "failed to validate metadata. receiver cannot be empty".into();
            }
            ValidationError::Next => return "failed to validate metadata: next is not JSON".into(),
            ValidationError::Port(reason) => (port, reason),
            ValidationError::Channel(reason) => (channel, reason),
        };
        let line = match reason {
            IdentifierError::Blank => 41,
            IdentifierError::Separator => 45,
            IdentifierError::Length { .. } => 49,
            IdentifierError::Character => 53,
        };
        let module = self.release.module().trim_start_matches("github.com/");
        let tag = self.release.tag();
        let message = reason.log(id);
        format!(
            "failed to validate metadata: {message}: invalid identifier [{module}@{tag}/modules/core/24-host/validate.go:{line}]"
        )
    }

    /// Classify, decode and validate a memo. The fork checks length after
    /// the exact-key map check and before the typed metadata pass.
    #[must_use]
    pub fn on_recv(self, source: &[u8]) -> Receive {
        let Ok(root) = parse(source) else {
            return Receive::NotForward;
        };
        if forward_field(&root).is_none() {
            return Receive::NotForward;
        }
        if self.rules == MemoRules::Fork && source.len() > MAX_MEMO_BYTES {
            return Receive::Error(format!(
                "forward memo length {} exceeds {MAX_MEMO_BYTES} bytes",
                source.len()
            ));
        }
        let route = match self.rules.decode_metadata(&root, source) {
            Err(error) => {
                return Receive::Error(format!("error parsing forward metadata: {error}"));
            }
            Ok(None) => {
                return match self.rules {
                    MemoRules::Upstream => Receive::NilForwardPanic,
                    MemoRules::Fork => Receive::Error("forward metadata is null".into()),
                };
            }
            Ok(Some(route)) => route,
        };
        let next = route.next.as_ref().and_then(|memo| memo.as_deref().ok());
        match self.validate_route(
            route.receiver.as_bytes(),
            route.port.as_bytes(),
            route.channel.as_bytes(),
            next,
        ) {
            Ok(()) => Receive::Forward(route),
            Err(error) => {
                Receive::Error(self.validation_message(error, &route.port, &route.channel))
            }
        }
    }
}
