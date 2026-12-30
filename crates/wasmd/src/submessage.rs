//! Submessage outcomes shared by wasmd v0.54.12 and v0.60.11.
//! The caller owns the child cache and maps its native Wasm types.

use alloc::{format, string::String, vec::Vec};
use cosmos_sdk_gas::ChargeError;

/// How the call to the child dispatcher finished, before the parent
/// is charged. A child that handled its own panic returned normally.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChildExit {
    /// A success or an ordinary keeper error.
    Returned,
    /// Wasmd caught an SDK out-of-gas panic from the child.
    OutOfGas,
    /// A different child panic must be propagated after charging.
    Panicked,
}

/// A submessage that must use a separate SDK meter. The dispatcher
/// borrows the parent meter when the requested gas equals or exceeds
/// the parent's remaining allowance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LimitedGas(u64);

impl LimitedGas {
    /// Select the child meter before dispatch. Both keepers subtract
    /// `GasConsumed` from `Limit` using Go `uint64` arithmetic, including on
    /// an infinite meter whose Limit is the maximum uint64 value.
    #[must_use]
    pub const fn select(
        parent_limit: Option<u64>,
        consumed: u64,
        requested: Option<u64>,
    ) -> Option<Self> {
        let limit = match parent_limit {
            Some(limit) => limit,
            None => u64::MAX,
        };
        match requested {
            Some(units) if units < limit.wrapping_sub(consumed) => Some(Self(units)),
            _ => None,
        }
    }

    /// Initial SDK gas available to this submessage.
    #[must_use]
    pub const fn units(self) -> u64 {
        self.0
    }

    /// Settle on the restored parent before processing a reply or
    /// propagating a panic. Only a recovered out-of-gas panic spends the
    /// entire allowance. An ordinary error pays for work done so far.
    #[must_use]
    pub const fn charge(self, consumed: u64, out_of_gas_panic: bool) -> (u64, &'static str) {
        if out_of_gas_panic {
            (self.0, "Sub-Message OutOfGas panic")
        } else {
            (consumed, "From limited Sub-Message")
        }
    }

    /// Bill the parent as in wasmd's `dispatchMsgWithGasLimit`. Pass the
    /// parent's `TransactionGas::consume_deferred` or its tracing adapter.
    ///
    /// An ordinary return bills raw child usage, which may exceed the cap
    /// if the child recovered an error itself. The parent charge is still
    /// inside wasmd's recovery handler. If it panics, that handler charges
    /// the cap for a gas panic or charges raw usage again for another panic.
    /// A charge made inside the handler cannot be caught a second time.
    ///
    /// # Errors
    ///
    /// Returns the final parent charge error. The caller still owns the
    /// child's result and discards its cache on any unrecovered failure.
    pub fn settle(
        self,
        consumed: u64,
        exit: ChildExit,
        mut charge: impl FnMut(u64, &'static str) -> Result<(), ChargeError>,
    ) -> Result<(), ChargeError> {
        let (units, label) = self.charge(consumed, exit == ChildExit::OutOfGas);
        let result = charge(units, label);
        if exit == ChildExit::Returned
            && let Err(error) = result
        {
            let exhausted = matches!(error, ChargeError::OutOfGas { .. });
            let (units, label) = self.charge(consumed, exhausted);
            charge(units, label)?;
        }
        result
    }
}

/// Which outcomes the parent contract requested.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplyOn {
    /// No callbacks.
    Never,
    /// Call back only on successful completion.
    Success,
    /// Allow the parent to handle a failed child.
    Error,
    /// Call back for both outcomes.
    Always,
}

/// Next step after executing one submessage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action<T, E> {
    /// Commit the child and process the next sibling.
    Continue,
    /// Roll back and return this error to the caller.
    Abort(E),
    /// Call the parent on the resulting state. A successful child
    /// contributes its writes and events, a failed child contributes none.
    Reply(Result<T, E>),
}

impl<T, E> Action<T, E> {
    /// Whether to commit the cache and emit its events before proceeding.
    #[must_use]
    pub const fn commits(&self) -> bool {
        matches!(self, Self::Continue | Self::Reply(Ok(_)))
    }
}

impl ReplyOn {
    /// Whether the parent needs successful response data and Wasm events.
    #[must_use]
    pub const fn on_success(self) -> bool {
        matches!(self, Self::Success | Self::Always)
    }

    /// Whether a parent may recover from a child error.
    #[must_use]
    pub const fn on_error(self) -> bool {
        matches!(self, Self::Error | Self::Always)
    }

    /// Resolve a completed SDK submessage. The caller handles host stops
    /// such as a missing state proof or an unwinding gas panic separately.
    #[must_use]
    pub fn after<T, E>(self, result: Result<T, E>) -> Action<T, E> {
        match result {
            Ok(_) if !self.on_success() => Action::Continue,
            Err(error) if !self.on_error() => Action::Abort(error),
            outcome => Action::Reply(outcome),
        }
    }
}

/// An error as seen by the Wasm dispatcher. The deterministic marker must
/// be on the outer error. A keeper wrapping it removes that marker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplyError<'a> {
    /// The explicit, deterministic contract result.
    Deterministic(String),
    /// An ordinary SDK error, including a wrapped deterministic error.
    Redacted {
        /// SDK module namespace.
        codespace: &'a str,
        /// Registered ABCI code in this namespace.
        code: u32,
    },
}

impl ReplyError<'_> {
    /// Convert the error for the contract's reply entry point.
    #[must_use]
    pub fn into_text(self) -> String {
        match self {
            Self::Deterministic(text) => text,
            Self::Redacted { codespace, code } => format!("codespace: {codespace}, code: {code}"),
        }
    }
}

/// Views of the same successful child for the SDK event manager and
/// the Wasm reply. Keep the application's own event representation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChildEvents<E> {
    events: Vec<E>,
    wasm: bool,
}

impl<E> ChildEvents<E> {
    /// Supply the cache's events followed by the messenger's events.
    /// The dispatcher drops exactly the SDK "message" events. For Wasm
    /// it sorts attributes in place, so the manager also sees the sorted
    /// attributes. Equal keys keep their original order.
    #[must_use]
    pub fn new<A>(
        mut events: Vec<E>,
        wasm: bool,
        fields: impl Fn(&mut E) -> (&str, &mut [A]),
        key: impl Fn(&A) -> &str,
    ) -> Self {
        events.retain_mut(|event| {
            let (kind, attrs) = fields(event);
            if kind == "message" {
                return false;
            }
            if wasm {
                attrs.sort_by(|left, right| key(left).cmp(key(right)));
            }
            true
        });
        Self { events, wasm }
    }

    /// The events visible to a successful reply handler.
    #[must_use]
    pub fn reply(&self) -> &[E] {
        if self.wasm { &self.events } else { &[] }
    }

    /// Move events into a reply when no event manager needs a copy.
    #[must_use]
    pub fn into_reply(self) -> Vec<E> {
        if self.wasm { self.events } else { Vec::new() }
    }

    /// Move all surviving events into the parent event manager.
    #[must_use]
    pub fn into_committed(self) -> Vec<E> {
        self.events
    }
}
