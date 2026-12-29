//! Staking keys shared by vote and reward processing. An address field
//! includes its SDK length byte. A raw address omits that byte.

mod index;
mod redelegate;

pub use index::ValidatorIndex;
pub use redelegate::{
    RedelegationCheck, RedelegationError, RedelegationSource, RedelegationTiming,
    check_redelegation, redelegation_timing,
};

use alloc::string::ToString;
use alloc::vec::Vec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion, StoreLayout};

/// Validator records by operator address.
pub const VALIDATORS: u8 = 0x21;
/// Index from consensus address to operator.
pub const VALIDATORS_BY_CONS_ADDR: u8 = 0x22;
/// Delegations by delegator and validator.
pub const DELEGATION: u8 = 0x31;

/// Key of the staking delegation.
#[must_use]
pub fn delegation(delegator_field: &[u8], validator_field: &[u8]) -> Vec<u8> {
    [&[DELEGATION][..], delegator_field, validator_field].concat()
}

/// Bonded validator power by operator.
pub const LAST_VALIDATOR_POWER: u8 = 0x11;
/// Last total voting power.
pub const LAST_TOTAL_POWER: &[u8] = &[0x12];
/// Validator rank by potential consensus power.
pub const VALIDATORS_BY_POWER_INDEX: u8 = 0x23;
/// Reverse delegation index in collections-era SDKs.
pub const DELEGATION_BY_VAL_INDEX: u8 = 0x71;

/// Key of the last consensus power for an operator.
#[must_use]
pub fn last_validator_power(operator_field: &[u8]) -> Vec<u8> {
    crate::address_key(LAST_VALIDATOR_POWER, operator_field)
}

/// Rank a validator by big-endian consensus power. Keep the length byte
/// intact and complement each address byte so reverse iteration breaks
/// ties by ascending operator address. The caller supplies the SDK
/// length-prefixed field, as for the primary validator record.
#[must_use]
pub fn power_index(power: i64, operator_field: &[u8]) -> Vec<u8> {
    let mut key = Vec::with_capacity(9 + operator_field.len());
    key.push(VALIDATORS_BY_POWER_INDEX);
    key.extend_from_slice(&power.to_be_bytes());
    if let Some((len, address)) = operator_field.split_first() {
        key.push(*len);
        key.extend(address.iter().map(|byte| !byte));
    }
    key
}

/// Recover the operator from a trusted validator rank key. The SDK
/// skips the prefix, eight power bytes and a length byte.
#[must_use]
pub fn operator_from_power_index(key: &[u8]) -> Vec<u8> {
    key.get(10..)
        .unwrap_or_default()
        .iter()
        .map(|byte| !byte)
        .collect()
}

/// The terminal delegator address is raw in this index. This builder is
/// also used during migration from a layout without the reverse index.
#[must_use]
pub fn delegation_by_validator(validator_field: &[u8], delegator: &[u8]) -> Vec<u8> {
    [&[DELEGATION_BY_VAL_INDEX][..], validator_field, delegator].concat()
}

/// Keys affected by writing or deleting one delegation. The primary
/// record is always changed first. When present, the secondary record
/// stores an empty value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelegationKeys {
    /// Serialized delegation, ordered by delegator then validator.
    pub primary: Vec<u8>,
    /// Reverse lookup, absent on SDK v0.46.
    pub by_validator: Option<Vec<u8>>,
}

impl DelegationKeys {
    /// Removal follows the same primary-first order as a write. The
    /// application calls its removal hook before applying these deletes.
    pub fn into_keys(self) -> impl Iterator<Item = Vec<u8>> {
        core::iter::once(self.primary).chain(self.by_validator)
    }

    /// Write the encoded delegation and the empty reverse index when
    /// the chosen release maintains one.
    pub fn into_writes(self, value: Vec<u8>) -> impl Iterator<Item = (Vec<u8>, Vec<u8>)> {
        record_writes(self.primary, value, self.by_validator)
    }
}

/// Supply both address fields with the length byte included.
#[must_use]
pub fn delegation_keys(
    layout: StoreLayout,
    delegator_field: &[u8],
    validator_field: &[u8],
) -> DelegationKeys {
    let by_validator = match layout {
        StoreLayout::Legacy => None,
        StoreLayout::Collections => Some(delegation_by_validator(
            validator_field,
            delegator_field.get(1..).unwrap_or_default(),
        )),
    };
    DelegationKeys {
        primary: delegation(delegator_field, validator_field),
        by_validator,
    }
}

/// Validator history by block height.
pub const HISTORICAL_INFO: u8 = 0x50;
/// The end-block validator updates. An empty list still writes this key.
pub const VALIDATOR_UPDATES: &[u8] = &[0x61];

/// Historical records are decimal in the legacy layout and fixed-width
/// big-endian in collections. Callers performing a migration may need both
/// formats in one transaction.
#[must_use]
pub fn historical_info(layout: StoreLayout, height: i64) -> Vec<u8> {
    let prefix = &[HISTORICAL_INFO][..];
    match layout {
        StoreLayout::Legacy => [prefix, height.to_string().as_bytes()].concat(),
        StoreLayout::Collections => [prefix, &height.to_be_bytes()].concat(),
    }
}

/// Prune the contiguous range the staking keeper expires at this height.
/// The callback reads the specified record, deletes it when present and
/// returns whether it was present. The first missing key ends the search.
///
/// The result is the destination for the current record. A zero retention
/// setting still probes the current height but suppresses the write.
///
/// # Errors
/// Returns the first read or deletion error from the callback.
pub fn prune_history<E>(
    layout: StoreLayout,
    height: i64,
    keep: u32,
    mut remove_if_present: impl FnMut(i64, &[u8]) -> Result<bool, E>,
) -> Result<Option<Vec<u8>>, E> {
    let first = height.saturating_sub(i64::from(keep));
    for h in (0..=first).rev() {
        if !remove_if_present(h, &historical_info(layout, h))? {
            break;
        }
    }
    Ok((keep != 0).then(|| historical_info(layout, height)))
}

/// Order a historical validator set by decreasing consensus power and
/// then increasing consensus address. The operator address can differ.
/// Preserve input order when both fields match, as in `NewHistoricalInfo`.
pub fn sort_historical_validators<T>(validators: &mut [T], rank: impl Fn(&T) -> (i64, &[u8])) {
    validators.sort_by(|a, b| {
        let (power_a, address_a) = rank(a);
        let (power_b, address_b) = rank(b);
        power_b.cmp(&power_a).then_with(|| address_a.cmp(address_b))
    });
}

/// Unbonding delegations by delegator, then validator.
pub const UNBONDING_DELEGATION: u8 = 0x32;
/// Unbonding delegations by validator, then delegator.
pub const UNBONDING_DELEGATION_BY_VAL_INDEX: u8 = 0x33;
/// Redelegations by delegator, source and destination.
pub const REDELEGATION: u8 = 0x34;
/// Redelegations by source validator.
pub const REDELEGATION_BY_VAL_SRC_INDEX: u8 = 0x35;
/// Redelegations by destination validator.
pub const REDELEGATION_BY_VAL_DST_INDEX: u8 = 0x36;
/// Counter shared by unbonding delegations, redelegations and validators.
pub const UNBONDING_ID: &[u8] = &[0x37];
/// Index of the operation associated with an unbonding ID.
pub const UNBONDING_INDEX: u8 = 0x38;
/// Type tag of an indexed unbonding operation.
pub const UNBONDING_TYPE: u8 = 0x39;
/// Unbonding delegation queue, ordered by SDK time.
pub const UNBONDING_QUEUE: u8 = 0x41;
/// Redelegation queue, ordered by SDK time.
pub const REDELEGATION_QUEUE: u8 = 0x42;
/// Unbonding validators ordered by completion time and starting height.
pub const VALIDATOR_QUEUE: u8 = 0x43;
/// Parameters in the staking store after migration from x/params.
pub const PARAMS: &[u8] = &[0x51];

/// Check the entry limit before initiating a withdrawal, even if the new
/// amount could merge into an existing entry. Pass `None` for an absent
/// record and `Some(0)` for a stored record with no entries. Only v0.46
/// skips the parameter read when the record is absent.
///
/// # Errors
///
/// Propagates the keeper's error when reading the limit.
pub fn has_max_unbonding_entries<E>(
    version: SdkVersion,
    entries: Option<usize>,
    max_entries: impl FnOnce() -> Result<u32, E>,
) -> Result<bool, E> {
    if entries.is_none() && version == SdkVersion::Celestia(CelestiaSdk::V0_46) {
        return Ok(false);
    }
    Ok(entries.unwrap_or(0) >= max_entries()? as usize)
}

/// Primary unbonding delegation key.
#[must_use]
pub fn unbonding(delegator: &[u8], validator: &[u8]) -> Vec<u8> {
    [&[UNBONDING_DELEGATION][..], delegator, validator].concat()
}

/// Secondary unbonding index with an empty value.
#[must_use]
pub fn unbonding_by_validator(delegator: &[u8], validator: &[u8]) -> Vec<u8> {
    [
        &[UNBONDING_DELEGATION_BY_VAL_INDEX][..],
        validator,
        delegator,
    ]
    .concat()
}

/// Primary redelegation key.
#[must_use]
pub fn redelegation(delegator: &[u8], source: &[u8], destination: &[u8]) -> Vec<u8> {
    [&[REDELEGATION][..], delegator, source, destination].concat()
}

/// Secondary index ordered by source, delegator, destination.
#[must_use]
pub fn redelegation_by_source(delegator: &[u8], source: &[u8], destination: &[u8]) -> Vec<u8> {
    [
        &[REDELEGATION_BY_VAL_SRC_INDEX][..],
        source,
        delegator,
        destination,
    ]
    .concat()
}

/// Prefix for the SDK receiving-redelegation check. Both address fields
/// include their length byte. Any source under this prefix blocks a move.
#[must_use]
pub fn receiving_redelegations(delegator: &[u8], destination: &[u8]) -> Vec<u8> {
    redelegation_by_destination(delegator, &[], destination)
}

/// Secondary index ordered by destination, delegator, source.
#[must_use]
pub fn redelegation_by_destination(delegator: &[u8], source: &[u8], destination: &[u8]) -> Vec<u8> {
    [
        &[REDELEGATION_BY_VAL_DST_INDEX][..],
        destination,
        delegator,
        source,
    ]
    .concat()
}

/// Keys changed by one staking record. The primary holds its encoded
/// value and each secondary index stores a present, empty byte slice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordKeys<const N: usize> {
    /// Key for reading the current record or indexing it by operation ID.
    pub primary: Vec<u8>,
    secondary: [Vec<u8>; N],
}

impl<const N: usize> RecordKeys<N> {
    /// Remove keys in keeper order, starting with the primary.
    pub fn into_keys(self) -> impl Iterator<Item = Vec<u8>> {
        core::iter::once(self.primary).chain(self.secondary)
    }

    /// Set all records, including unchanged secondary indexes, in keeper
    /// order. Skipping an unchanged index would affect gas and IAVL versions.
    pub fn into_writes(self, value: Vec<u8>) -> impl Iterator<Item = (Vec<u8>, Vec<u8>)> {
        record_writes(self.primary, value, self.secondary)
    }
}

fn record_writes(
    primary: Vec<u8>,
    value: Vec<u8>,
    indexes: impl IntoIterator<Item = Vec<u8>>,
) -> impl Iterator<Item = (Vec<u8>, Vec<u8>)> {
    core::iter::once((primary, value)).chain(indexes.into_iter().map(|key| (key, Vec::new())))
}

/// The unbonding delegation and its validator index. Pass address fields
/// including their SDK length byte.
#[must_use]
pub fn unbonding_keys(delegator: &[u8], validator: &[u8]) -> RecordKeys<1> {
    RecordKeys {
        primary: unbonding(delegator, validator),
        secondary: [unbonding_by_validator(delegator, validator)],
    }
}

/// The redelegation and its source and destination indexes. Pass address
/// fields including their SDK length byte.
#[must_use]
pub fn redelegation_keys(delegator: &[u8], source: &[u8], destination: &[u8]) -> RecordKeys<2> {
    RecordKeys {
        primary: redelegation(delegator, source, destination),
        secondary: [
            redelegation_by_source(delegator, source, destination),
            redelegation_by_destination(delegator, source, destination),
        ],
    }
}

/// The operation stored under an unbonding ID, in SDK wire order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum UnbondingKind {
    /// Unbonding delegation.
    Delegation = 1,
    /// Delegation moving between validators.
    Redelegation = 2,
    /// Validator leaving the active set.
    Validator = 3,
}

/// ID allocated before looking up the existing entry. A wrapped zero is
/// still indexed, whereas a legacy entry has no associated counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnbondingId {
    /// SDK v0.46 appends each delegation entry without a counter read.
    Legacy,
    /// A new counter value, including on a merge.
    Indexed(u64),
}

impl UnbondingId {
    /// Read and advance the counter once on releases with operation IDs.
    /// Persist the indexed value as big-endian bytes before reading entries.
    ///
    /// # Errors
    /// Propagates an error reading or decoding the current counter.
    pub fn next<E>(
        layout: StoreLayout,
        read: impl FnOnce(&[u8]) -> Result<Option<u64>, E>,
    ) -> Result<Self, E> {
        match layout {
            StoreLayout::Legacy => Ok(Self::Legacy),
            StoreLayout::Collections => {
                let last = read(UNBONDING_ID)?.unwrap_or_default();
                Ok(Self::Indexed(last.wrapping_add(1)))
            }
        }
    }

    /// The ID field to encode for a newly appended entry.
    #[must_use]
    pub const fn value(self) -> u64 {
        match self {
            Self::Legacy => 0,
            Self::Indexed(id) => id,
        }
    }

    /// Return the first entry whose creation height and completion time
    /// match. A merge keeps the old ID and hold count. Both balances grow.
    /// The SDK enqueues the address pair once per call, even on a merge.
    pub fn merge_index(
        self,
        height: i64,
        completion_nanos: i128,
        entries: impl IntoIterator<Item = (i64, i128)>,
    ) -> Option<usize> {
        match self {
            Self::Legacy => None,
            Self::Indexed(_) => entries
                .into_iter()
                .position(|e| e == (height, completion_nanos)),
        }
    }

    /// Index a new operation after storing its primary record. Merged
    /// delegations keep the first operation's indexes and skip this call.
    ///
    /// # Errors
    /// Stops at the first failed write, before invoking any application hook.
    pub fn write_indexes<E>(
        self,
        kind: UnbondingKind,
        primary: Vec<u8>,
        mut set: impl FnMut(Vec<u8>, Vec<u8>) -> Result<(), E>,
    ) -> Result<(), E> {
        if let Self::Indexed(id) = self {
            set(unbonding_index(id), primary)?;
            set(unbonding_type(id), (kind as u64).to_be_bytes().to_vec())?;
        }
        Ok(())
    }
}

/// Type index for a tracked operation. Completion removes the operation
/// index while keeping this tag in the supported SDKs.
#[must_use]
pub fn unbonding_type(id: u64) -> Vec<u8> {
    [&[UNBONDING_TYPE][..], &id.to_be_bytes()].concat()
}

/// SDK unbonding operation index. The operation type has a separate key.
#[must_use]
pub fn unbonding_index(id: u64) -> Vec<u8> {
    [&[UNBONDING_INDEX][..], &id.to_be_bytes()].concat()
}

/// Unbonding queue key from SDK UTC time bytes with nine fractional digits.
#[must_use]
pub fn unbonding_queue(time: &[u8]) -> Vec<u8> {
    [&[UNBONDING_QUEUE][..], time].concat()
}

/// Redelegation queue key in the same time format as the unbonding queue.
#[must_use]
pub fn redelegation_queue(time: &[u8]) -> Vec<u8> {
    [&[REDELEGATION_QUEUE][..], time].concat()
}

/// Validator expiration index. The SDK prefixes the timestamp with its
/// byte length and stores the signed height in big-endian two's complement.
#[must_use]
pub fn validator_queue(time: &[u8], height: i64) -> Vec<u8> {
    [
        &[VALIDATOR_QUEUE][..],
        &(time.len() as u64).to_be_bytes(),
        time,
        &height.to_be_bytes(),
    ]
    .concat()
}

/// End-block queues read by the staking keeper. All supported SDKs
/// include the record scheduled exactly at the block's timestamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaturityQueue {
    /// Pending unbonding delegations.
    Unbondings,
    /// Pending redelegations, including inherited deadlines.
    Redelegations,
    /// Validators also have a height suffix.
    Validators {
        /// Current block height.
        height: i64,
    },
}

impl MaturityQueue {
    /// Half-open range for an SDK timestamp in UTC with nine fractional
    /// digits. Read through the current block's writes. Validator keys
    /// inside this range still require [`ValidatorQueueKey::is_mature`]
    /// because earlier timestamps can have later heights.
    #[must_use]
    pub fn range(self, time: &[u8]) -> core::ops::Range<Vec<u8>> {
        let mut end = match self {
            Self::Unbondings => unbonding_queue(time),
            Self::Redelegations => redelegation_queue(time),
            Self::Validators { height } => validator_queue(time, height),
        };
        let start = end[..1].to_vec();
        end.push(0);
        start..end
    }
}

/// Borrowed fields of a validator expiration key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidatorQueueKey<'a> {
    /// Timestamp as stored, including alternate spellings accepted by Go.
    pub time: &'a [u8],
    /// Height when unbonding began.
    pub height: i64,
}

impl<'a> ValidatorQueueKey<'a> {
    /// Require the staking queue prefix, one valid SDK time and one height.
    #[must_use]
    pub fn parse(key: &'a [u8]) -> Option<Self> {
        let fields = key.strip_prefix(&[VALIDATOR_QUEUE])?;
        let (length, rest) = fields.split_at_checked(8)?;
        let len = usize::try_from(u64::from_be_bytes(length.try_into().ok()?)).ok()?;
        let (time, height) = rest.split_at_checked(len)?;
        cosmos_sdk_types::time::parse_time_bytes(time)?;
        let height = i64::from_be_bytes(height.try_into().ok()?);
        Some(Self { time, height })
    }

    /// Compare both dimensions independently. An earlier timestamp can
    /// still have a later height. Block time uses the same SDK encoding.
    #[must_use]
    pub fn is_mature(self, block_time: &[u8], block_height: i64) -> bool {
        use cosmos_sdk_types::time::parse_time_bytes;

        // Go parses the key before comparing. Different byte strings may
        // represent the same instant, even with the same length.
        self.height <= block_height
            && matches!((parse_time_bytes(self.time), parse_time_bytes(block_time)),
                (Some(due), Some(now)) if due <= now)
    }
}

/// Drain mature unbonding or redelegation entries in SDK processing order.
/// The adapter supplies (completion time in Unix nanoseconds, hold count).
/// Entries at the block time are due. Only positive counts block completion.
///
/// This compacts once and preserves the order of entries that remain. Consume
/// the iterator completely before saving the record. On a keeper error the
/// caller must discard the partially drained record.
pub fn mature_entries<T>(
    entries: &mut Vec<T>,
    now_nanos: i128,
    timing: impl Fn(&T) -> (i128, i64),
) -> impl Iterator<Item = T> {
    entries.extract_if(.., move |entry| {
        let (completion_nanos, holds) = timing(entry);
        completion_nanos <= now_nanos && holds <= 0
    })
}

/// An effect of completing a pending withdrawal or redelegation.
#[derive(Debug, PartialEq, Eq)]
pub enum EntryStep<T> {
    /// Remove the unbonding ID index, including for a zero balance.
    DeleteIndex(u64),
    /// A withdrawal pays its remaining balance. A redelegation only
    /// reports the initial balance, since the stake already moved.
    Settle(T),
}

/// Drain due entries in keeper order. Legacy records have neither
/// holds nor an ID index. Indexed keepers delete each ID immediately
/// before processing its entry, even when there is nothing to pay.
///
/// The adapter must apply the steps in order and discard the in-memory
/// record on failure. The iterator retains the order of surviving entries.
pub fn completion_steps<T>(
    layout: StoreLayout,
    entries: &mut Vec<T>,
    now_nanos: i128,
    timing: impl Fn(&T) -> (i128, i64),
    id: impl Fn(&T) -> u64,
) -> impl Iterator<Item = EntryStep<T>> {
    let due = mature_entries(entries, now_nanos, move |entry| {
        let (time, holds) = timing(entry);
        match layout {
            StoreLayout::Legacy => (time, 0),
            StoreLayout::Collections => (time, holds),
        }
    });
    due.flat_map(move |entry| {
        let delete = match layout {
            StoreLayout::Legacy => None,
            StoreLayout::Collections => Some(EntryStep::DeleteIndex(id(&entry))),
        };
        delete
            .into_iter()
            .chain(core::iter::once(EntryStep::Settle(entry)))
    })
}

/// Delete the validator and both indexes in keeper order. Both address
/// fields include their length byte. Derive the power key only after
/// removing the consensus index. The caller invokes removal hooks last.
///
/// # Errors
/// Propagates the first failed deletion or power conversion.
pub fn delete_validator<E>(
    operator_field: &[u8],
    consensus_field: &[u8],
    power: impl FnOnce() -> Result<i64, E>,
    mut delete: impl FnMut(Vec<u8>) -> Result<(), E>,
) -> Result<(), E> {
    delete(crate::address_key(VALIDATORS, operator_field))?;
    delete(crate::address_key(VALIDATORS_BY_CONS_ADDR, consensus_field))?;
    delete(power_index(power()?, operator_field))
}
