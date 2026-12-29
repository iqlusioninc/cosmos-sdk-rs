//! Staking validator descriptions. Applications keep their protobuf types.

use core::fmt;

/// An exact match tells `MsgEditValidator` to retain the previous field.
pub const KEEP_DESCRIPTION: &str = "[do-not-modify]";

/// Borrowed fields of a staking validator description.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Description<'a> {
    /// Public validator name.
    pub moniker: &'a str,
    /// External identity.
    pub identity: &'a str,
    /// Validator website.
    pub website: &'a str,
    /// Contact for reporting security issues.
    pub security_contact: &'a str,
    /// Free-form validator details.
    pub details: &'a str,
}

/// The first field that exceeded its SDK byte limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DescriptionLength {
    /// Field name in SDK error text.
    pub field: &'static str,
    /// Original Go string length in bytes.
    pub actual: usize,
    /// Largest allowed byte count.
    pub maximum: usize,
}

impl fmt::Display for DescriptionLength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid {} length; got: {}, max: {}",
            self.field, self.actual, self.maximum
        )
    }
}

impl core::error::Error for DescriptionLength {}

impl<'a> Description<'a> {
    /// Apply `Description.EnsureLength` in SDK field order. Pass `str::len`
    /// for UTF-8 or the node's wire byte counter for escaped Go strings.
    ///
    /// # Errors
    ///
    /// Returns the first field over its limit.
    pub fn validate(self, byte_len: impl Fn(&str) -> usize) -> Result<(), DescriptionLength> {
        for (field, value, maximum) in [
            ("moniker", self.moniker, 70),
            ("identity", self.identity, 3000),
            ("website", self.website, 140),
            ("security contact", self.security_contact, 140),
            ("details", self.details, 280),
        ] {
            let actual = byte_len(value);
            if actual > maximum {
                return Err(DescriptionLength {
                    field,
                    actual,
                    maximum,
                });
            }
        }
        Ok(())
    }

    /// Apply `Description.UpdateDescription`. Empty fields clear the old
    /// value. Only an exact [`KEEP_DESCRIPTION`] preserves it. The caller
    /// checks for an empty message before loading a validator.
    ///
    /// # Errors
    ///
    /// The resulting description must pass [`Self::validate`].
    pub fn updated(
        self,
        edit: Self,
        byte_len: impl Fn(&str) -> usize,
    ) -> Result<Self, DescriptionLength> {
        let pick = |old: &'a str, new: &'a str| if new == KEEP_DESCRIPTION { old } else { new };
        let result = Self {
            moniker: pick(self.moniker, edit.moniker),
            identity: pick(self.identity, edit.identity),
            website: pick(self.website, edit.website),
            security_contact: pick(self.security_contact, edit.security_contact),
            details: pick(self.details, edit.details),
        };
        result.validate(byte_len)?;
        Ok(result)
    }
}
