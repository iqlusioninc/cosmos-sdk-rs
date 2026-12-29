//! Validator-oriented unbonding and redelegation lookups.

use alloc::vec::Vec;

use super::{
    REDELEGATION_BY_VAL_DST_INDEX, REDELEGATION_BY_VAL_SRC_INDEX,
    UNBONDING_DELEGATION_BY_VAL_INDEX, redelegation, unbonding,
};
use crate::{address_key, length_prefixed};

/// Secondary staking records ordered first by the validator being queried.
/// Values are empty. Resolve each matching key before reading the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidatorIndex {
    /// Entries withdrawing from this validator.
    Unbonding,
    /// Entries moving stake away from this validator.
    RedelegationSource,
    /// Entries moving stake to this validator.
    RedelegationDestination,
}

impl ValidatorIndex {
    const fn tag(self) -> u8 {
        match self {
            Self::Unbonding => UNBONDING_DELEGATION_BY_VAL_INDEX,
            Self::RedelegationSource => REDELEGATION_BY_VAL_SRC_INDEX,
            Self::RedelegationDestination => REDELEGATION_BY_VAL_DST_INDEX,
        }
    }

    /// Prefix for the ordered scan. The validator field includes its length byte.
    #[must_use]
    pub fn prefix(self, validator_field: &[u8]) -> Vec<u8> {
        address_key(self.tag(), validator_field)
    }

    /// Resolve one index key to its primary staking key. The SDK takes the
    /// final address from all remaining bytes after its length byte and
    /// recomputes the length. Return None for an unrelated prefix, missing
    /// address, or a length that cannot be represented by the SDK.
    #[must_use]
    pub fn primary(self, index: &[u8]) -> Option<Vec<u8>> {
        let bytes = index.strip_prefix(&[self.tag()])?;
        let (validator, rest) = field(bytes)?;
        if self == Self::Unbonding {
            return Some(unbonding(&last(rest)?, validator));
        }
        let (delegator, rest) = field(rest)?;
        let other = last(rest)?;
        let (source, destination) = if self == Self::RedelegationSource {
            (validator, other.as_slice())
        } else {
            (other.as_slice(), validator)
        };
        Some(redelegation(delegator, source, destination))
    }
}

fn field(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let size = usize::from(*bytes.first()?);
    if size == 0 {
        return None;
    }
    bytes.split_at_checked(1 + size)
}

fn last(bytes: &[u8]) -> Option<Vec<u8>> {
    let (_, address) = bytes.split_first()?;
    if address.is_empty() {
        return None;
    }
    length_prefixed(address).ok()
}
