//! ICS-02 client recovery gates, before the light client updates any state.

use crate::{
    Height, IbcGo,
    host::{Identifier, IdentifierError},
};
use alloc::{format, string::String};

/// First failure in `MsgRecoverClient` after the application's signer check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryIdError {
    /// The subject fails ICS-24 client identifier validation.
    Subject(IdentifierError),
    /// The substitute fails ICS-24 client identifier validation.
    Substitute(IdentifierError),
    /// The same valid identifier was supplied twice.
    Same,
}

/// Keeper precondition and Go log prefix, without the SDK error suffix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryError {
    /// The subject is still active (client/24).
    ActiveSubject(String),
    /// The substitute has no later state (client/26).
    NonIncreasingHeight(String),
    /// The substitute is not active (client/29).
    InactiveSubstitute(String),
}

impl IbcGo {
    /// Check both host identifiers in message order, then require distinct clients.
    ///
    /// # Errors
    /// Returns the first invalid identifier or an identical pair.
    pub fn validate_recovery_ids(
        self,
        subject: &[u8],
        substitute: &[u8],
    ) -> Result<(), RecoveryIdError> {
        self.validate_identifier(Identifier::Client, subject)
            .map_err(RecoveryIdError::Subject)?;
        self.validate_identifier(Identifier::Client, substitute)
            .map_err(RecoveryIdError::Substitute)?;
        if subject == substitute {
            return Err(RecoveryIdError::Same);
        }
        Ok(())
    }

    /// Check the subject before loading the substitute or querying its module.
    ///
    /// # Errors
    /// An active client cannot be recovered.
    pub fn check_recovery_subject(self, id: &str, status: &str) -> Result<(), RecoveryError> {
        if status == "Active" {
            return Err(RecoveryError::ActiveSubject(match self {
                Self::V8 => String::from("cannot recover Active subject client"),
                Self::V10 => format!("cannot recover subject client ({id}) with status {status}"),
            }));
        }
        Ok(())
    }

    /// Check the substitute with the keeper's read order. The heights callback
    /// returns (subject, substitute). In v10 even a status read may call Wasm,
    /// so do not perform a later lookup after a failed precondition.
    ///
    /// # Errors
    /// Returns the first read error unchanged or a mapped keeper error.
    pub fn check_recovery_substitute<S: ?Sized, T: AsRef<str>, E>(
        self,
        id: &str,
        state: &mut S,
        status: impl FnOnce(&mut S) -> Result<T, E>,
        heights: impl FnOnce(&mut S) -> Result<(Height, Height), E>,
        error: impl Fn(RecoveryError) -> E,
    ) -> Result<(), E> {
        let check_status = |state: &mut S| {
            let value = status(state)?;
            let found = value.as_ref();
            if found != "Active" {
                return Err(error(RecoveryError::InactiveSubstitute(match self {
                    Self::V8 => format!("substitute client is not Active, status is {found}"),
                    Self::V10 => format!(
                        "cannot recover client using substitute client ({id}) with status {found}"
                    ),
                })));
            }
            Ok(())
        };
        let check_heights = |state: &mut S| {
            let (subject, substitute) = heights(state)?;
            if subject >= substitute {
                return Err(error(RecoveryError::NonIncreasingHeight(format!(
                    "subject client state latest height is greater or equal to substitute client state latest height ({subject} >= {substitute})"
                ))));
            }
            Ok(())
        };
        match self {
            Self::V8 => {
                check_heights(state)?;
                check_status(state)
            }
            Self::V10 => {
                check_status(state)?;
                check_heights(state)
            }
        }
    }
}

impl RecoveryError {
    /// SDK client error code assigned to the first failed precondition.
    #[must_use]
    pub const fn code(&self) -> u32 {
        match self {
            Self::ActiveSubject(_) => 24,
            Self::NonIncreasingHeight(_) => 26,
            Self::InactiveSubstitute(_) => 29,
        }
    }
}

impl core::fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ActiveSubject(msg) => write!(f, "{msg}: invalid recovery client"),
            Self::NonIncreasingHeight(msg) => write!(f, "{msg}: invalid height"),
            Self::InactiveSubstitute(msg) => write!(f, "{msg}: client state is not active"),
        }
    }
}

impl core::error::Error for RecoveryError {}
