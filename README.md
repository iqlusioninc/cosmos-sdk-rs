# cosmos-sdk-rs

Shared Rust libraries for [Celestia](https://github.com/celestiaorg/celestia-rs),
[Gaia](https://github.com/iqlusioninc/gaia-rs) and
[Osmosis](https://github.com/iqlusioninc/osmosis-rs). The crates cover release identity, coin validation,
fixed-point arithmetic, validator rewards, missed votes, bank writes, store keys, gas accounting,
direct and Amino sign documents, CometBFT consensus, adjacent block verification, commitment proofs and snapshot imports.

Each application selects the effective SDK module from the executing Go
binary, including any replacement in its `go.mod`. Chain upgrades, the app
version in a header, IBC versions, store names and module wiring stay in
the application. Two applications can select different SDKs in one process.

## Supported releases

| SDK module | Tag | Missed votes | Window position |
| --- | --- | --- | --- |
| [celestiaorg/cosmos-sdk](https://github.com/celestiaorg/cosmos-sdk/tree/v1.31.2-sdk-v0.46.16/x/slashing) | v1.31.2-sdk-v0.46.16 | 0x02, one boolean per key | offset |
| [celestiaorg/cosmos-sdk](https://github.com/celestiaorg/cosmos-sdk/tree/v0.52.12/x/slashing) | v1.29.4-sdk-v0.50.14, v1.31.0-sdk-v0.50.14, v0.51.8, v0.52.1, v0.52.6, v0.52.8, v0.52.12 | 0x12, bitmap | offset |
| [celestiaorg/cosmos-sdk](https://github.com/celestiaorg/cosmos-sdk/tree/v0.53.11/x/slashing) | v0.53.11 | 0x12, bitmap | offset |
| [osmosis-labs/cosmos-sdk](https://github.com/osmosis-labs/cosmos-sdk/tree/v0.50.14-v30-osmo/x/slashing) | v0.50.14-v30-osmo | 0x10, bitmap | height since validator start |
| [cosmos/cosmos-sdk](https://github.com/cosmos/cosmos-sdk/tree/v0.53.9/x/slashing) | v0.53.9 | 0x02, bitmap | offset |

These are revisions supported by the listed components. The crates do
not implement a complete ABCI application.

To identify the SDK in a Go checkout, run
`go list -m -json github.com/cosmos/cosmos-sdk` and pass the resulting
`Path` and `Version` to `SdkVersion::from_module`. If the dependency has
a `Replace` entry, use that entry's path and version instead. Unknown
pairs and local paths return `None`. The caller can enumerate supported
pairs through `SdkVersion::SUPPORTED`.

## Selecting modules for one binary

`ModuleVersions` records the SDK, ibc-go, x/evidence, wasmd, packet-forward
and token factory revisions independently. An application can keep one such value per executing
release. For example, the Osmosis v33 pins are

```rust
use cosmos_sdk_version::{EvidenceVersion, IbcVersion, ModuleVersions, PacketForwardVersion, SdkVersion, TokenFactoryVersion, WasmdVersion};

const MODULES: ModuleVersions = ModuleVersions {
    sdk: SdkVersion::OsmosisV0_50_14V30,
    ibc: IbcVersion::UpstreamV8_8_0,
    evidence: EvidenceVersion::UpstreamV0_1_1,
    wasmd: Some(WasmdVersion::V0_54_12),
    packet_forward: Some(PacketForwardVersion::UpstreamV8_2_0),
    token_factory: Some(TokenFactoryVersion::OsmosisV33_0_0),
};
```

For a checkout, `ModuleVersions::from_modules` accepts effective Go
module paths and tags. The required third pair identifies the module
that owns x/evidence. Celestia's legacy v0.46 binary uses the SDK pair
twice because it includes the keeper. Newer binaries use the effective
`cosmossdk.io/x/evidence` module, including Celestia's replacement at
v0.1.2-celestia. An unknown replacement or mismatched embedded SDK
returns `None`.
The [module comparison](conformance/modules.sh) checks the pinned
applications. Pass wasmd, packet-forward and token factory as the last
three arguments. Use `None` for each absent keeper. The token factory
pair comes from the Osmosis application module and release tag for v33,
or the effective `github.com/cosmos/tokenfactory` dependency for Gaia.
Celestia passes `None` for this field. The separate
Celestia v1 driver uses v6.1.2, which has no v8 or v10 adapter. Run `bash conformance/modules.sh ../celestia-rs/conformance ../osmosis ../gaia`
from this workspace.

The [Celestia v12 comparison](conformance/upgrade) uses the exact Go
manifest from the recorded upgrade. Its SDK v0.53.11 and IBC
v8.8.0-celestia pins apply to that build. The ten original releases
retain their own fixture sets. A chain selects its upgrade independently.

`cosmos_sdk_ibc::IbcGo::for_release` selects the v8 or v10 host rules.
It returns `None` for Celestia's legacy v6 module. That binary has a
separate execution driver. `cosmos_sdk_wasmd::Version` reexports
`WasmdVersion`, so callers can pass the selected release to host calls
without translating it again.

## Using the crates

```rust
use cosmos_sdk_slashing::MissedBlocks;
use cosmos_sdk_version::SdkVersion;

let sdk = SdkVersion::OsmosisV0_50_14V30;
let votes = MissedBlocks::for_sdk(sdk);
let position = votes.position(10_000, 12_042, 10_000, 0).unwrap();
let key = votes.key(&[7; 20], position.index).unwrap();
assert_eq!(key[0], 0x10);
assert_eq!(position.index, 2042);
```

`SigningInfo::after_bond` initializes the consensus address and Unix
epoch on first bond. On later bonds it changes only the start height.
The signing fixture compares bytes written by the slashing keeper on all
ten SDK releases, including the existing cursor, jail and tombstone fields.
Applications provide their protobuf timestamp type and address encoder.

Enable the `params` feature for `params::Params::validate` and
`params::minimum_signed`. The keeper rounds to the nearest even integer
on exact halves. For a five-block window a signing rate of 0.5 requires
two signatures, while a seven-block window requires four. The fixtures
compare 63 parameter and threshold cases per SDK release, plus four
nil-decimal cases on each release with `Params.Validate`. Consumers that
only need signing records can leave the decimal dependency disabled.

The 1,024-bit chunks store their length and words in big-endian order.
The chunk number in the key is little-endian. Callers select how to read
existing data. Celestia consumes declared words up to the chunk capacity,
Gaia preserves fixed-size headers and Osmosis requires canonical bytes.

`MissedBlocks::record` returns the new counter and which records to write.
Callers that already hold a bitmap can use `record_bitmap` to change it
in place. An unchanged vote still advances and records the offset for
Celestia and Gaia. The Osmosis fork skips that signing-info write.
Use `SigningWindow::downtime` with the previous commit's voting power
to check both strict thresholds and select the distribution height.
For an eligible validator, `Downtime::execute` calls the application's
`DowntimeKeeper` to charge stake, jail the validator, read the release
time and clear missed votes. Each application owns the store, events
and gas charges. Only persist the signing record on success.

The Hub SDK returns a staking jail error. Osmosis and modern Celestia
continue with the vote reset. Legacy staking has no jail error result.
Osmosis keeps the signing offset because its vote index is relative to
the bonding height. The other SDKs reset it. The staking comparison
runs 24 vote sequences per SDK and checks the call order and saved
signing bytes on successful penalties and on staking errors. The
modern fixtures exercise the actual BeginBlock entry point.

## Equivocation evidence

`cosmos_sdk_slashing::evidence::Equivocation::handle` runs the evidence
keeper for one consensus address. The application supplies the effective
`EvidenceVersion`, header, consensus age limits and a keeper backed by
its block cache. It discards that cache on error. Only evidence older
than both age limits expires. The historical v0.46 keeper checks the key
and age before consulting staking. Later versions consult staking first.
The v0.1.2-celestia fork ignores removed validators while upstream v0.1.1
and v0.2.0 return the staking error.

The shared handler orders the penalty, jail, tombstone and persistence
calls. The application supplies its staking hooks and maps keeper errors.
`evidence::record` derives the store key and wraps canonical equivocation
bytes in the Cosmos SDK Any envelope. To verify read order, penalties and
stored bytes for 21 scenarios per SDK, run
`bash conformance/evidence/compare.sh ../celestia-rs/conformance ../osmosis ../gaia`.

## Basic transaction checks, timeouts and memos

`tx::validate_basic` checks the decoded fee, explicit payer and signature
count in SDK order. The application decodes coin amounts and supplies
payer and signer callbacks. The checker uses constant space to track
missing and negative amounts. It resolves signers only after checking
for an empty signature list. [Go wrapper comparisons](conformance/ante/basic)
cover v0.46 and the later wrappers across all ten SDK versions.

`cosmos_sdk_types::tx::Rules` selects the two ante decorators by SDK
release. A height equal to the timeout is valid for delivery. Gaia's SDK
and Celestia v0.53.11 reject equality during ordinary CheckTx and accept
it before the first commit. Only Gaia checks timestamps. The caller chooses the execution phase,
supplies normalized timestamps and maps diagnostics to SDK error codes.

The memo limit counts wire bytes. A callback loads the limit at most once.
Only SDK v0.46 reads the parameter on an empty memo. The
[Go comparison](conformance/ante) checks 144 decisions on each of the
ten supported SDKs, including the number of parameter reads.

## Sign documents

`cosmos_sdk_signing::body::UnknownFields` tracks the SDK noncritical
field bit, including the flag returned on strict rejection. Its optional
flat reader preserves the known body fields for a strict decoder. Only
upstream v0.53.9 recognizes the unordered and timestamp fields in this
matrix. All releases recognize both extension lists. Validate the
contents of known fields and nested messages in the application.

`cosmos_sdk_signing::Direct` borrows the original transaction body, chain ID
and authentication data. It writes the direct sign bytes into a single buffer.
For auxiliary signers the application supplies the public key, sequence
and optional tip. The registered SDK v0.46 handler signs the tip when
present, even if it is an empty message. Later handlers use `x/tx` and omit
the tip. The application still checks who can sign in each mode.

### Legacy Amino

`cosmos_sdk_signing::transaction_signers` preserves first occurrence
order across messages. For an explicit fee payer, SDK v0.46 compares
its original spelling with canonical account addresses. The newer
SDKs compare decoded bytes. Each application supplies its account codec
and the ordered signer fields of its own message types.
[Signer fixtures](conformance/signing/signers) cover all ten SDKs.

`cosmos-sdk-signing` writes the common sign document in SDK field order,
including decimal strings for integer fields and the SDK's escaping rules.
The application supplies the fee coin and message encoders, preserving the
exact order of both lists. Its selected SDK decides whether to supply
the additional v0.53 timeout and unordered fields. A caller handling Go
strings can pass raw bytes so every invalid byte receives its own escape.

The encoder produces JSON for signing. Transaction validation and
signature verification stay in the application.

## Go JSON decoding and encoding

The JSON codec, string diagnostics, Unicode casing, varint, hex and base64
decoders, integer parsers, UTC and duration codecs and amd64 compiler conversions
live in [go-compat-rs](https://github.com/iqlusioninc/go-compat-rs).
The SDK pins a single revision of the Go compatibility crates. IBC uses the
signed conversion for numeric forwarding timeouts and the unsigned one for
connection delay heights. IBC heights and identifiers use base-10
`strconv.ParseUint` semantics. Bank metadata validation and voucher trace
parsing share the channel identifier rule, including its twenty-digit
limit. The middleware version still determines whether
to reject an out-of-range duration before conversion.

The query and Comet adapters decode proof fields and transaction result
data with Go's padded standard base64 alphabet. They ignore CR and LF
when decoding and count them in byte offsets. Verification operates on
the resulting bytes. An empty value still requires a proof of absence.

`cosmos_sdk_json::decode` reads JSON using Go's `encoding/json` v1 rules.
Use `parse` for `json.Unmarshal` and `parse_first` for a single
`json.Decoder.Decode` call. When only validity, source range or depth
matters, use `check_valid` or `first_value`. The decoded tree preserves
number text and every object member in source order, including duplicate
keys. The scanner, builder, visitor and destructor use explicit stacks.

For a Go struct with ASCII field tags, `decode::ascii_field_index` prefers
an exact spelling and then the first case-insensitive match in declaration
order. For one routing key in a generic map, `Value::map_field` returns the
last exact match, including an explicit null. The map lookup also checks
that every numeric value can be represented as a finite float64.

With the optional `structs` feature, `structure::read` projects a document
onto a fixed Go struct schema. It merges repeated pointer fields, reuses
slice entries and preserves raw JSON bytes. Host adapters can apply custom
checks and distinguish a Go method failure from a saved type error.
Schemas that used `Type::Int` now use `cosmos_sdk_json::structure::INT`.
This constant applies the SDK's amount rules through a `Type::TextMethod`
callback. The generic Go decoder has no dependency on SDK numeric types.
See [the Go comparisons](conformance/json/README.md) for examples.

Use `cosmos_sdk_json::normalize` for Amino inline JSON and other fields
that Go decodes as `interface{}` before marshaling. It sorts decoded
keys, validates overwritten fields and uses the last of equal keys.
Arrays retain their order. Both decoding and writing are iterative.
If a caller has already parsed and edited the tree, `marshal_sorted`
writes that tree directly. For an ordered map, `marshal_ordered` instead
places a repeated key at its last position in the input.

`cosmos_sdk_json::float64` formats numbers decoded through Go's generic
JSON interface. It preserves negative zero, rounds shortest decimal ties
to even, uses fixed point for magnitudes from 1e-6 up to 1e21 (exclusive)
and rejects non-finite values. Use it only for fields decoded as `float64`.
A raw JSON fragment or a typed integer has different preservation rules.
See the [Go comparisons](conformance/json/README.md).

`cosmos-sdk-json` quotes raw strings for byte or text buffers.
A malformed Go string produces one escaped replacement character per
invalid byte. A literal replacement character stays literal. The signing
crate re-exports the string writers for existing callers.

For serialized documents, `escape_encoded` preserves whitespace, key
order, duplicate keys and existing escapes. Use `Escaping::Go` to match
Go's `json.HTMLEscape` for contract messages and Amino JSON.
`Escaping::HtmlOnly` preserves the literal line separators used by
Celestia event attributes. The [codec comparisons](conformance/json)
use the Go standard library.

## Summing integer coins

For decoded coins, `cosmos_sdk_coins::integer::new_coins` removes zero
amounts, sorts by denomination and validates the result against the
selected SDK. Call `integer::validate` directly to check the supplied
order. Osmosis accepts additional Unicode letters and digits.
`integer::safe_sub` normalizes only the payment before subtracting it
from a balance and reporting any negative entries.

For two sorted lists, `cosmos_sdk_coins::integer::add` merges equal
denominations in a single pass after checking both input orders. It borrows
each application's coin type. `cosmos_sdk_coins::integer::subtract` takes
an ordered payment and returns the nonzero differences. The vesting keeper
uses it for released payments, including rounded zeroes. Bank authorizations
borrow the denomination strings while computing the remaining spend limit.

`cosmos_sdk_coins::CoinTotals` accumulates one validated SDK coin at a
time. Each addition checks the 256-bit boundary before the next input.
Consuming the accumulator yields nonzero amounts in denomination order.
Use it where the SDK sums coins, including the native Wasm message
encoder. Keep validation of already sorted transaction lists separate.
The [Wasm fixtures](crates/coins/tests/fixtures/wasm-coins.tsv) include
zero amounts, repeated denominations, mixed case and sums beyond 128 bits.
Regenerate them with `bash conformance/wasmd/replies/generate.sh ../osmosis ../gaia`.

For each validated send coin, `cosmos_sdk_coins::bank::debit_unlocked`
checks the spendable amount and returns the new balance including locked
funds. The caller still loads the balance, writes the result and emits
events. SDK v0.46 can panic when the lock exceeds the balance. The helper
returns this outcome as a typed error for the application's recovery path.

For module mint and burn, use `cosmos_sdk_coins::bank::SupplyChange`
after updating the module balance. Read the raw supply for each coin in
order, apply the change and use `supply_write` to remove a zero total or
store the new amount. The Osmosis query offset stays separate. Keep these
writes in the same transaction cache as the balance update.

Use `bank::spendable_coin` for the single-denomination query and the
IBC v10 full-balance transfer. It takes the balance and locked amount
read in that order. A negative difference raises the SDK coin panic in
this query even when a modern send would report insufficient funds.

## Decimal coins and validator rewards

The distribution keeper calls `BlockAllocation::for_commit` with the
executing SDK version, height and previous vote count. Every release
records the proposer on every block. After height one the Osmosis fork
allocates fees every 50 blocks. The other SDKs allocate at each height,
with a separate proposer share in v0.46. Celestia v0.53.11 defers
allocation when the previous commit is empty. A nonempty vote list
with zero total power still sends the fees to the community pool.

`cosmos-sdk-coins` processes canonical decimal coin sets in one pass
after checking the denomination order. For repeated denominations, each
product or quotient is rounded before accumulation. Splitting whole coins
from change also happens before amounts of the same denomination are
combined.

`distribution::Allocation` reserves the community tax, truncates each
validator's fraction of the total voting power and truncates the product
again. Commission uses round-to-even multiplication. The SDK v0.46
adapter reserves the previous proposer's share as well. Pass the fees still
available after any proposer payment to `Allocation::distribute`. For each
vote in commit order, it looks up the validator, calculates and credits
the reward, then subtracts it before reading the next vote. Even a zero
reward goes through the keeper. The application handles the zero-power
case, store charges and crediting the final remainder to the community
pool. Sixteen allocations have identical results across all ten Go SDKs
when the legacy proposer share is zero.

The `distribution::period_increase` function divides the current rewards
by the validator's tokens, truncating each denomination separately. When
the validator has no tokens left, the keeper credits the community pool
and deducts the same decimals from outstanding rewards. Both writes
precede the historical update, even for an empty reward list.

The distribution keeper closes a validator's current period with
`distribution::Period`. Celestia SDK v0.52.12 and v0.53.11 add the new
reward ratio before releasing the previous record and recover a decimal
overflow as a keeper error. The other supported SDKs release the old
reference first and propagate the Go panic. SDK v0.53.9 requires
historical records during reward calculations. A public read of an
absent record returns the default in all supported releases.

SDK v0.53.9 checks a historical reference count after the uint32
increment. Earlier keepers check it first and can store a count of
three. All releases delete the record when the last reference is
released. The comparison runs the staking hook that acquires a reference
and checks its writes to history and delegator starting info.

After retaining that period, use `distribution::StartingInfo::from_shares`
with the updated validator rate and remaining delegation shares. The keeper
truncates the token conversion to 18 decimal places. `StartingInfo::encode`
stores that stake as a scaled integer, including the string `0` for zero.
The distribution comparison checks 100 starting records across the ten releases.

Use `distribution::DelegationRewards` to accrue between slashes. The
caller handles a delegation created at the current height and iterates
events in store order. Each newer period reads both historical ratios
before applying its slash. The next interval reads the shared boundary
again. The last interval reconciles stake with the validator exchange
rate before accessing history. The [Go comparison](conformance/distribution)
checks the read sequence and amounts across all ten releases, including
ignored periods, full slashes and a stake difference of three decimal atoms.

`distribution::withdrawal_source` checks for a validator before asking
staking for its delegation. Osmosis, Gaia and the Celestia v0.50 forks
return the staking error when the delegation is gone. Celestia v0.46
reports the distribution error. Celestia v0.51.8 and later look up the
delegator's accrued rewards first. Store and proof failures propagate
to the caller in every version.

`distribution::split_commission` rounds the validator's cut once, with
ties to even. `distribution::withdrawal` caps each delegation reward at
the corresponding outstanding balance before splitting whole coins
from change. Starting in Celestia SDK v0.50, the staking hook accrues
whole coins for a later withdrawal. Osmosis, Gaia and Celestia v0.46
pay them immediately. `Withdrawal::settle` preserves the order of writes
to validator outstanding rewards and the community pool. Gaia skips
the pool write when no coins remain.

`distribution::validator_commission` preserves fractional commission for
the validator. A fractional-only withdrawal still writes commission and
outstanding rewards. A whole-coin payment resolves its destination after
both writes. All ten SDK releases use this order.

At validator creation, `cosmos_sdk_store::distribution::initial_validator_rewards`
returns four ordered key and value pairs. Apply each to the distribution
store, including the empty commission and outstanding reward records.
The historical reference and current period both start at one. The
first self-delegation then closes the current period as usual.

At validator removal, `distribution::validator_removal` subtracts the
entire decimal commission. Osmosis and Celestia credit fractional change
before the bank transfer. Gaia resolves the destination even for fractional
commission and can redirect blocked payments to the community pool.
`ValidatorRemoval::settle` credits the remaining outstanding rewards
and removes validator records in keeper order.

To reproduce 250 period transitions, 40 zero-token closures, 50 reference
changes, 120 delegator withdrawals, 100 validator withdrawals, 200 validator
removals and 20 missing stake lookups,
pass the Celestia conformance directory and the two application checkouts
to the comparison script.

```sh
bash conformance/distribution/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
```

Staking calls `distribution::record_slash` before reducing a validator's
stake. The hook closes the current reward period, retains a reference and
writes the event at the current block height. Gaia propagates an error
returned by the reference update. Osmosis and modern Celestia continue
to the event write. A panic stops the hook on every release. Celestia
v0.46 only has a panic path for this operation.

When calculating a delegation's rewards, the keeper applies slashes in
period order. The shared routines truncate the stake after each slash.
A final stake that exceeds the current delegation by up to three decimal
atoms rounds down to the current stake. A larger discrepancy is an error.

## Issuing and redeeming delegation shares

The staking grant adapter checks `ValidatorPolicy::permits` before decoding
the optional token limit. It charges for each visited validator, including
the matching entry. `StakeUpdate::spend` then distinguishes an unchanged
unlimited grant, a reduced limit and an exhausted grant. The SDK rewrites
even the unlimited case. The staking comparison exercises all three
outcomes, rejections and gas across the ten supported SDK revisions.
The v0.46 coin error omits the remaining amount. Later releases include it.

`cosmos_sdk_coins::staking::PowerReduction` converts stake to potential
and active voting power. Inactive validators skip the conversion. The
reduction defaults to one million base units and can be set independently
of the SDK version. The Go comparison covers 126 conversions per SDK,
including custom reductions, inactive validators and signed boundaries.

Use `LastPower::from_store` when reading the committed validator set.
Celestia and Osmosis compare the bytes of each stored power with the
new encoding. Gaia's SDK v0.53 compares the decoded integer. Feed
`PowerUpdates` the whole selected set in descending power-index order
and mark removals. `PowerDelta` also supports replay of changed operators
when membership is fixed. Both keep the total-power write when two
updates cancel out. Nine end-block traces per SDK check the record bytes,
ordered ABCI powers and total against the Go staking keeper.

For a changing validator set, pass last powers keyed by raw operator
address to `ValidatorSelection`. The keeper bounds its reverse index
scan by the validator limit. Use `PowerReduction::ranked` on each record
to decide whether to stop, keep a validator or run the bonding hooks.
All ten Go keepers reject jailed records before checking power and stop
at zero power before checking status. The Celestia and Osmosis keepers
panic on invalid records. Gaia returns an error. The Rust API preserves
that distinction as data. Call `select` for
each admitted operator and include the full token amount for new bonds.
Visit `removals` in the returned order, adding each departing validator's
tokens with `unbond` before deleting its last power. Apply the single
net pool transfer, if present, before saving total power. Fourteen more
cases per SDK compare the order of updates and the exact bank amounts,
including stake smaller than one consensus power unit.

`cosmos_sdk_coins::staking::ExchangeRate::unbond_shares` validates the
request against a delegation. Use the returned share count with
`remove_shares` to calculate the actual token payment and the validator's
new balances. A partial withdrawal can return fewer tokens than the
request. The last share holder receives any remaining tokens.

`cosmos_sdk_coins::staking::cancel_unbonding` takes entries in stored order.
It checks the first matching creation height and permits cancellation at
the completion time. A partial cancellation reduces both balances by the
requested amount, preserving earlier slashes. The caller delegates those
tokens back before applying the change. The Go comparison runs 18 cases
through each SDK's staking message server.

`ExchangeRate::should_jail_after_unbond` checks the operator's remaining
shares at the validator's original exchange rate. It rounds to SDK decimal
precision before truncating to whole tokens. Equality with the minimum
keeps the validator active. The comparison calls `Keeper.Unbond` in all
ten releases and reads back each validator, covering 28 cases per release.

The shared `ExchangeRate::add_tokens_from_delegation` method prices a deposit
before updating either validator balance. A validator with no shares issues
one share per token. Existing shares with zero backing produce the SDK's
insufficient shares error, even for a zero deposit. The Go comparison calls
the validator method on 70 inputs per release and checks the issued shares
and both resulting balances.

The Go comparison sets up a validator and delegation in memory and calls
the staking keeper and validator on all ten SDKs. It checks both rejected
requests and the balances after redemption.

```sh
bash conformance/staking/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
```

`cosmos_sdk_store::staking::UnbondingId` separates the v0.46 append-only
keeper from the indexed releases. In the newer keepers the counter advances
before lookup. The first match on creation height and exact completion
time keeps its original ID. Only new entries receive ID and type indexes.
The address pair is queued for every call. The staking comparison checks
eight successive operations per Go keeper, including changes of one
nanosecond and repeated additions to an earlier entry.

At BeginBlock, `cosmos_sdk_store::staking::prune_history` starts at the
first expired height and walks backwards to the first missing record.
It returns the key for the new history when retention is enabled.
`sort_historical_validators` orders current validator records by power
and breaks ties by consensus address. The staking comparison exercises
nine retention cases per Go keeper, including a shorter window, gaps,
equal powers, height zero and disabled history.

### Validator release

For `MsgUnjail`, the application first loads the validator and its
self-delegation. `UnjailError` preserves the v0.46 slashing codes for
missing records and the staking codes returned by newer releases.
`check_unjail_stake` truncates the token value after the exchange-rate
calculation and checks the minimum before the jail flag. Only then
does the keeper read signing info. If a record exists,
`check_unjail_signing` enforces the tombstone and the deadline.
The comparison runs 52 cases against the staking and slashing keepers
of each SDK release and checks the ABCI code, codespace and message.

### Validator slashing

Use `PowerReduction::slash_target` after checking the factor. Deduct the
amounts assessed on earlier unbonding and redelegation entries before
calling `validator_slash`. It clamps the burn between zero and the current
stake and rounds up the effective fraction for the distribution hook.
The v0.46 keeper can run the hook and rewrite the validator for a zero
burn. Later keepers return early. `BondStatus::pool` selects the module
to debit for positive burns.

The staking comparison checks both pools and hook fractions at the
infraction height. Its 24 cases per SDK include empty stake, zero power,
fractional truncation and burns capped by the current balance. The chain
still owns the historical stake scans, hook errors and actual writes.

For a full keeper, build a `SlashCharge` before the validator lookup and
bind a `SlashKeeper` to the bonded or unbonding validator. Pass the current
height and token balance to `execute`. It runs the modification hook before
checking the height, visits withdrawals before outgoing redelegations for
past infractions, and closes the distribution period before the final burn.
The application supplies the block cache, hook error policy and bank writes.
Discard the cache on any error.

For each unbonding delegation, feed the stored entries to
`UnbondingSlash::apply` in order. Persist each returned replacement
before visiting the next entry. Subtract `assessed()` from the validator
target even when earlier slashes have already consumed the balance.
Burn only `burned()` from the not-bonded pool. Mature entries on hold
remain eligible after v0.46. The comparison records the delegation after
every write for 50 cases per keeper, including exact completion times.

For a redelegation, use `RedelegationSlash::assess` once per entry.
If `check_unbonding()` is true, read pending withdrawals again for each
eligible entry and persist each debit in order. A partial debit leaves
the original share calculation intact. The v0.46 keeper skips the scan
and can still unbond shares when the token assessment rounds to zero.

Cap the shares at the current delegation and run the unbond hooks. Pass
the resulting validator status and actual payout to `record_unbond`.
The 54 cases per keeper check both burn amounts, their order, the
intermediate writes and the destination's final tokens and shares.

### Validator descriptions

Use `cosmos_sdk_coins::staking::Description` to borrow the five fields
of a validator. `validate` checks their lengths in SDK order. `updated`
first substitutes the old value for each exact `[do-not-modify]` marker.
An empty field clears its value. The message handler checks for a wholly
empty edit before reading the operator. Pass `str::len` for UTF-8 or a
function that returns the original wire byte length if the node escapes
non-UTF-8 Go strings.

### Validator creation

After checking the operator address, pass the coin amount, key presence,
description and wire fields to `ValidatorCreation::validate_basic`. The
legacy application also checks the delegator address first. Pass `None`
for an invalid coin. Keep an omitted numeric field empty so the SDK can
distinguish it from an explicit zero.

Call `check_commission` before looking up the owner. Celestia's v0.46
keeper rereads the minimum when reporting a rate below the floor. Later
Celestia releases also enforce a 25% or 60% ceiling. Gaia and Osmosis
use the validator's own maximum and the standard 100% bound. The caller
still checks key uniqueness, the bond denomination, description lengths
and consensus key types, in that order.

### Validator edits

`ValidatorEdit::validate_basic` reads the minimum self-delegation before
the proposed commission. It skips both for an empty description. Call
`check_commission` before reading the validator. The legacy SDK defers
the minimum commission read to the keeper. Later versions also check it
here. Celestia adds a 25% or 60% maximum depending on the SDK release.
After the validator's rate checks and modification hooks,
`check_minimum` compares a new minimum with the old value and then the
total tokens. The keeper comparisons cover these read counts and the
first error when several fields are invalid.

### Validator commission

Use `cosmos_sdk_coins::staking::CommissionRates` to validate the initial
rates and later edits. An edit must wait 24 hours. The maximum change
limits increases only. After validation, `commission_below_minimum` reads
the keeper minimum, including the extra metered read on a v0.46 rejection.

The message handler also checks `SdkVersion::max_commission_rate_pct`.
Celestia SDK v0.50 and v0.51 cap the proposed rate at 25% and v0.52
raises the cap to 60%. Legacy v0.46, Osmosis and upstream v0.53 have no
additional message cap. The [staking comparison](conformance/staking/compare.sh)
checks the fork constants and keeper behavior against the pinned modules.

### Funding a delegation

After the before-delegation hook, call `staking::delegation_transfer` with
the incoming tokens' bond status, the validator's status and the keeper's
`subtractAccount` flag. A direct delegation uses the bank's vesting-aware
account transfer. A redelegation or cancellation moves tokens between
staking modules only when the pool changes. The caller applies the bank
operation before issuing shares. The Go comparison checks the bank calls
and error order for all 32 input combinations on each supported SDK.

### Staking indexes

`staking::delegation_keys`, `staking::unbonding_keys` and
`staking::redelegation_keys` group each primary record with its indexes.
The SDK v0.46 layout omits the ordinary delegation's validator index.
Use `into_writes` to store the
serialized primary and each empty index in keeper order. Use `into_keys`
to delete them in that same order. The caller handles the operation ID,
completion queue and application hooks separately.

Use `staking::ValidatorIndex::prefix` with a length-prefixed operator to
scan withdrawals, outgoing redelegations or incoming redelegations in store
order. Its `primary` method recovers the full record key from each index
key. The final address extends to the end of the key, as in the Go keeper.
A missing primary or invalid index must stop replay.

### Completing validator unbonding

For each mature entry, check the validator status and use
`cosmos_sdk_coins::staking::ValidatorQueue::for_sdk`. The v0.46 keeper
deletes the queue entry once the entire batch succeeds. Later releases
skip validators on hold, delete ID indexes in stored order, save the
unbonded validator and remove its address from the queue. A validator
with no shares is removed after the status write. The saved record keeps
its unbonding IDs. The application supplies the store and removal hooks.

`ValidatorQueue::remove_operator` filters an entry when a validator
rejoins the bonded set. The v0.46 keeper compares stored strings. Later
keepers decode the operator and each queued address before comparison.
They preserve the spelling and order of the remaining entries. Delete
the time and height key when the returned list is empty.

When no shares remain, `cosmos_sdk_coins::staking::check_removal`
checks the bond status and remaining tokens before resolving the consensus
key. `cosmos_sdk_store::staking::delete_validator` removes the operator
record, consensus index and power index in that order. The distribution
and slashing hooks follow. Slashing deletes the address to public key
mapping and keeps the signing information.

### Unbonding entry limits

Call `staking::has_max_unbonding_entries` before appending or merging a
withdrawal. A missing delegation record skips the limit read on v0.46.
Later keepers read the limit even for the first withdrawal. A stored
empty record always incurs the read. The staking comparison checks the
decision and the parameter read against each pinned Go keeper.

### Redelegation checks and timing

Pass the source and destination to `staking::check_redelegation` in transfer
order. The keeper rejects identical operators before reading state, then
looks up the destination first. It checks for an incoming move before
loading the existing record. Only a present record requires reading
the entry limit. A missing source uses staking error 31 on SDK v0.46
and 44 on later versions. The returned validators are the ones read
before unbonding. The caller still performs the share and bank operations.

After redeeming the source shares, read the validator again and pass its
status to `cosmos_sdk_store::staking::redelegation_timing`. A bonded source
starts a new wait. An unbonding source keeps its deadline and height. An
unbonded source completes immediately with Go's zero timestamp.

If the withdrawal removed the source validator, the SDK release determines
the result. Celestia's v0.46 fork starts a new wait, newer Celestia and
Osmosis return the missing-validator error, and Gaia's v0.53.9 completes
immediately. The helper preserves the keeper's duration parameter read
because it affects gas. The staking conformance tests call
`BeginRedelegation` in every supported Go module and compare the read,
response time and entry height.

## Vesting accounts

`cosmos_sdk_coins::vesting::Grant::for_message` chooses the stored
schedule for a continuous or delayed account. Pass Unix seconds. Celestia
since SDK v0.50 requires a positive message start strictly before the
end. Its v0.46 keeper checks the interval first, then substitutes the
block time for a zero start. Gaia and Osmosis supply only an end and
use the block time as the continuous start. They can store an account
whose end has already passed. Delayed accounts omit the start from
storage. The caller handles address checks, account creation and payment.

`GrantKind::checks` resolves message availability and the order of the
bank and account lookups. Select the checks before decoding either
address. Run them at the corresponding keeper steps after the message
fields pass validation. Permanent locks and timed grants check send
permissions before the recipient. Modern periodic grants reverse that
order. The legacy periodic keeper skips the module blocklist. The Go
comparison records all three operations under eight combinations of
bank settings and recipient state.

`PeriodicGrant::for_message` checks the start and every period before
the keeper touches the recipient. Celestia v0.46 validates each amount
before the length in `ValidateBasic` and sums the coins after the account
lookup. Later Celestia SDKs reject periodic creation. Gaia and Osmosis
check each length first and accumulate the amounts in the message server.
Run `checks()` in order, then call `end_time()` after allocating the base
account. Go adds signed 64-bit lengths with wrapping arithmetic. Only the
modern constructor checks the final end against the start. The comparison
includes 38 cases per host with bank calls and stored grant totals.

`cosmos_sdk_coins::vesting::Schedule` evaluates continuous, delayed,
periodic and permanently locked accounts at a Unix second. A continuous
release uses the SDK's decimal quotient and then rounds each coin to the
nearest even integer at a tie. A periodic release tells the keeper how many
periods to sum. The keeper can leave later payments undecoded.

`Schedule::vested` also applies that decision to the whole account.
It decodes completed payments in order, grouping shared denominations
in one accumulator. Continuous accounts retain amounts that round to
zero in the vested list. `vesting::unvested` subtracts that list from the
original grant and `vesting::locked` deducts the delegated vesting.
The [Go comparison](conformance/vesting/compare.sh) checks all three
getters on 60 multi-denomination cases per SDK.

`Delegated` tracks one denomination. Delegation consumes locked coins
first. A refund consumes delegated free coins first and can exceed the
tracked total after an exchange-rate change. The caller still owns the
account representation and validates coin ordering and amounts.

The seven Celestia SDKs from v1.29.4-sdk-v0.50.14 onward extend unexpired
continuous and delayed schedules when a reward uses a denomination in the
original grant. The legacy Celestia, Osmosis and upstream Gaia SDKs leave
the original amount unchanged. Osmosis clawback accounts have a separate
schedule and are outside this API.

`DelegatedCoins::delegate` uses the balance before the bank debit and the
unvested coins at block time. It applies each payment to the running
delegated balances. `DelegatedCoins::undelegate` refunds delegated free
coins first and then delegated vesting coins. Nonzero
balances return in SDK denomination order. Applications provide their
own coin encoding and keep the account unchanged on a failed update.

The [Go comparison](conformance/vesting) runs 30 account creations, 432
release traces, 48 delegation cases and five refund sequences per SDK. It inspects the
persisted account from the message server with a stub bank. Optionally
pass the Celestia v12 checkout as a fourth argument to include its pinned
SDK alongside the other ten graphs.

```sh
bash conformance/vesting/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
```

## Gas accounting

`cosmos-sdk-gas` provides the SDK's persistent and transient store costs
and the block meter used by Gaia and Celestia. A transaction that exactly
uses the remaining gas succeeds. A later transaction cannot start. Each
caller chooses when to charge for a failed transaction, applies its own
gas floor and decides which writes to keep. A nonpositive consensus
maximum leaves the block unlimited.

`TransactionGas` separates a finite zero limit from an infinite meter.
It remembers the descriptor and uncapped total of the first charge over
the limit. Applications handle error conversion, unwinding and charge traces.
On overflow `infinite` resets consumption to zero as in Go, while
`infinite_saturating` preserves the Rust adapters' existing saturated
value. Both signal overflow. [Go vectors](conformance/gas) compare the
three application store packages.

The store methods on `GasConfig` emit a separate charge for each SDK
meter call, including zero-byte reads. The flat read charge precedes the
lookup. Both write byte charges precede the mutation. Iterator seeks charge
the current record and then the flat cost, including when the iterator is
created. All ten SDK versions agree on the order and cost of these steps
in the [store comparison](conformance/gas).

`cosmos_sdk_gas::MeteredCursor` owns one prefetched row. Opening an
empty range charges one flat seek. For a nonempty range the first row
is billed on open and again on advance. Later advances bill the row
being left, even at the end of the range. A failed charge stops the
next lookup. The application supplies the store and gas meter.

`cosmos_sdk_coins::bank::get_balance` and `get_supply` build the native
keeper keys and return zero only for an absent key or a decoded zero.
The caller chooses a balance codec and supplies a metered read. Native
supply reads use the total even on Osmosis. The gRPC `supply_of` query
also reads its signed adjustment on that SDK. The [bank comparison](conformance/bank)
checks single reads and account scans on all three applications.

The `ante` module charges transaction bytes and incomplete signatures
during simulation. The application chooses the per-byte rate, loads the
key and calls the meter in decorator order. The SDK uses wrapping
multiplication here. The [Go comparison](conformance/ante) also checks
signature charges and error order. All supported releases charge for
Ed25519. Only the upstream v0.53.9 gas consumer accepts it. Signature
verification and multisig traversal remain in the application.

The staking `ExchangeRate` converts between delegated tokens and shares.
A new validator starts at one share per base unit. Updating a delegation
uses the validator's rate before the transfer. Recording the next reward
period truncates the stake. Reconciling a prior period uses the rounded
value. The keeper controls the order of state reads and hooks.
After redemption, `BondStatus::remove_after_unbond` checks the
validator's remaining shares. Only an unbonded validator with no shares
is removed immediately. A validator still unbonding retains its record
until the queue completes, even if its final delegation is gone.

## Timestamps and durations

`cosmos_sdk_types::time` accepts seconds and nanoseconds from a header
or protobuf timestamp. Staking, authz and feegrant queue keys use
`sortable` for UTC with exactly nine fractional digits. The shared Go
layout parser accepts a one-digit hour and a comma before the fraction.
It parses exactly nine bytes after the separator, so `.+00000006` and
`.000000006` both mean six nanoseconds. Negative zero parses as zero.
Validator queue maturity compares parsed instants and checks height
independently. For events, `format_rfc3339_nano` omits trailing fractional zeros. `unix_nanos`
compares instants in the full signed seconds range, including times
before 1970. Use `split_unix_nanos` after applying a duration. Its signed
seconds remain wide until the caller converts to a storage type. The
nanosecond field is always nonnegative. For elapsed time in Go's
`time.Duration` range, `saturating_sub(a, b)` returns the signed difference
and saturates at either limit.

For protobuf JSON, `format_json_timestamp` and `format_json_duration`
return unquoted strings with zero, three, six or nine fractional digits.
For example a negative millisecond is `-0.001s`. Go's text form for the
same duration is `-1ms`. Use `parse_duration` and `go_duration_string`
for that syntax. [Go fixtures](conformance/time) cover both forms.

## Store operations

`cosmos-sdk-store` builds keys from length-prefixed address fields and
denomination bytes. The application owns Bech32 validation and Go string
conversion. `bank::balance_writes` returns two operations in keeper order.
SDK v0.46 writes the primary first, checks the reverse index and inserts a
single zero byte if needed. Collections versions write an empty index
value before the primary even on updates. The caller applies the operations
through its metered store or replay overlay and handles any rollback.

The `auth::next_account_number` helper reads the keeper's counter and
returns the assigned number and one pending write. The v0.46 keeper uses
a protobuf wrapper. Newer Celestia releases and Gaia read that key only
when the collections counter is missing. Osmosis starts at zero in that
case. [Go keeper traces](conformance/ante) check the read order, stored
bytes and result against each of the ten releases.

`auth::account_writes` and `auth::removal_keys` preserve the order of
the primary account and its unique number index. Collections removes the
previous reference before checking uniqueness even when the number is
unchanged. SDK v0.46 writes the account first and never loads the old
record. A failed uniqueness check rolls back with the host's cache.

The `wasmd` module builds code, contract, history and secondary index
keys and encodes the per-height transaction counter. Contract addresses
are raw bytes. Pass the SDK length-prefixed creator to the creator index.
[Key vectors](conformance/wasmd) compare wasmd v0.54.12 and v0.60.11.

All three SDKs order raw store keys lexicographically. For a prefix scan,
`prefix_end` carries past trailing `0xff` bytes and returns an unbounded
end for an empty or all-`0xff` prefix. For an inclusive last key,
`inclusive_end` appends one zero byte. Using the latter for an exact key
keeps its longer extensions out of the range.

For an existing bank balance, `cosmos_sdk_coins::bank::BalanceCodec`
reads a decimal amount or an older serialized Coin. The key determines
the denomination. Celestia and Gaia use the compatible keeper parser.
Osmosis replay checks the exact decimal and protobuf encodings before
accepting a recorded value. Missing keys, proof errors and transaction
amounts stay separate from that fallback.

`cosmos_sdk_coins::bank::first_disabled` checks the modern bank send
settings before execution. It reads the default once for a nonempty
request and stops at the first disabled denomination. An explicit false
override is an empty protobuf value. A missing override inherits the
default. Store or proof errors propagate to the caller. Celestia v0.46
keeps its list in the legacy parameter subspace. Use
`first_disabled_for` with the executing SDK when serving more than one
release. The legacy path requests the full parameter record per coin,
including duplicates. `SendParam::resolve` uses the first matching entry.
The modern path ignores that list and reads the per-denomination keys.

`cosmos_sdk_coins::bank::send_coins` sequences a single transfer. Gaia's
SDK validates the amount and applies restrictions before debiting. Modern
Celestia releases debit first. Osmosis runs its blocking and tracking
hooks before the debit and applies restrictions afterwards. Celestia
v0.46 has no restriction step. The keeper credits the final recipient
before creating a missing account, then emits transfer and message events.

Use `bank::transfer_stake` for delegations and refunds. A delegation
keeps the source balances from before the debit for vesting accounting.
A refund debits unlocked module coins and emits the spent event before
looking up the delegator. The Osmosis keeper also checks for clawback
accounts on delegation and calls both send hooks in either direction.
The [bank fixtures](conformance/bank/README.md) compare these operations
with the Go keepers, including the state left in a failed cache.

Call `bank::check_multi_send_counts` before validating the parties.
Accumulate each side separately with `CoinTotals` and call
`bank::check_multi_send_totals` after the last output. This preserves
the v0.46 rules for multiple senders and mismatched denominations,
including which amount mismatch ends the comparison first. The keeper
retains responsibility for address checks and overflow recovery.

`cosmos_sdk_coins::bank::multi_send` drives the single-input keeper in the
order of the selected SDK. Osmosis runs every output's hooks before the
debit. Celestia credits each output before looking up its account. Gaia's
upstream SDK prepares all recipients before the debit. Applications supply
the cache, events and hooks, validate totals and enforce recipient limits.
The first error stops the operation, so the caller can discard the cache.

[Go bank fixtures](conformance/bank/README.md) record keeper calls, event
order and balances for all three applications. Run the comparison with
`cargo test --locked -p cosmos-sdk-coins --test bank`.

`bank::RemainingLimit::subtract` merges sorted spend limits and payments,
retains signed differences and checks the SDK integer bounds on every
operation. Its `authorize` method checks available funds before metering
the recipient list. The application maps the decision to its own errors,
grant update or deletion. `grants::remove_from_queue` handles the SDK's
swap removal and per-entry charge when a grant expires or is spent.
The [authorization comparison](conformance/authz) covers 108 decisions,
remaining balances and gas totals on each of the three SDKs.

`cosmos_sdk_json::governance::check_metadata` applies the proposal message
server's metadata checks before the keeper inspects deposit ratios or byte
limits. A document that cannot decode as `ProposalMetadata` remains opaque.
A decoded document must agree with the proposal's title and summary on SDKs
that have those fields. The v0.46 schema uses a string for `authors` and
has no separate proposal text to compare.

`cosmos_sdk_types::governance::Limits` takes the application's configured
maximum. Zero selects the SDK default of 255 bytes. Gaia and Osmosis supply
10,200 bytes. Pass the original Go string lengths to `check_proposal` after
validating the deposit. The keeper checks metadata, then summary, then title.
Votes use `check_metadata` alone.

`cosmos_sdk_coins::governance` validates single and weighted governance votes.
It checks weight and choice together before checking for duplicates, then
compares the total with one. The keeper keeps each accepted weight's original
spelling. `cosmos_sdk_store::governance` supplies the proposal, deposit and vote
keys, the collections voting index and the two deadline queues. A scan
through a deadline includes all IDs at that exact nanosecond. Applications check voter eligibility and
set the metadata limit. The [Go comparison](conformance/governance)
covers all eleven SDK profiles and compares 46 ballots, including stored
keys and values for the 14 accepted votes.

`VoteCounter` accepts the bonded validator set and a reader for the
keeper's weighted vote type. For each voter, record each delegation with
the voter's options and retain the ballot under the corresponding
operator address. A validator's self-delegation follows the same path.
`finish` counts the remaining power of validators who voted. Failed
delegations leave the tally and the validator's share deductions intact.

`ValidatorPower` deducts the shares of direct voters before converting
the validator's remaining shares to tokens. `Tally::decide` uses decimal
power for the quorum, veto and approval tests. Only the reported counts
are truncated. Reaching quorum is sufficient, while a veto or a majority
must exceed its threshold. The Go comparison runs 24 tallies per profile
for outcomes, deposit handling and keeper calls, plus a multi-validator
case for overrides and self-delegation.

After the tally, `Decision::settle` separates execution, rejection and
conversion to regular voting. An unsuccessful expedited vote keeps its
deposit. The new deadline uses the original voting start. For proposals
that never reached voting, `DepositDisposition::inactive` applies the
configured burn policy or the v0.46 refund.

The modern SDKs register `MsgCancelProposal`. Check the route with
`SdkVersion::has_proposal_cancellation`, decode the signer and load the
proposal before calling `check_cancellation`. The proposer can still cancel
at the voting deadline. Apply `cancellation_payment` to each deposited
coin separately and refund each depositor. Route only the nonzero totals
with `ChargeDestination::resolve`. The distribution module address funds
the community pool. An empty destination burns the charges.

`DepositRule::Initial` checks all rounded minima on submission.
`DepositRule::Each` checks for one payment that reaches its truncated
minimum, including on the initial deposit. Both use the expedited minimum
when appropriate. The ordinary minimum defines the accepted denominations.
The legacy keeper skips those filters. All keepers use `is_all_gte` on the
accumulated deposit to decide when voting can start. The comparison covers
31 legacy cases and 62 per later SDK, including repeat payments.

`feegrant::all_message_types_allowed` meters the configured entries and then
the requested messages through the first denial. A borrowed set keeps
membership checks independent of list length. `feegrant::period_denoms_covered`
walks the two validated lists once. The [fee grant comparison](conformance/feegrant)
checks 358 filter and subset cases across all ten SDK pins, covering the
legacy keeper and the v0.1.1 and v0.2.0 modules.

`feegrant::Basic` and `feegrant::Periodic` accept the application's coin
type and subtraction routine. A payment at the exact expiration time is
allowed. On a reset, the keeper switches to the entire remaining lifetime
balance when a denomination would exceed that balance. The comparisons
include 300 payment decisions, removal flags, updated balances and reset
times. Discard changes when a payment fails.

Account keys use the raw address as the terminal field. Updating the
account also rewrites its `accountNumber` index. Staking stores the list of
validator updates even when that list is empty. Rewriting a value affects
its IAVL version and the app hash. The staking helpers encode unbonding
and redelegation records, reverse indexes and time queues. For unbonding
validators the queue key also includes the starting height. An entry
matures only once the block reaches both that height and the completion
time. The [queue comparison](crates/store/tests/fixtures/validator-queue.tsv)
checks the encoding and both boundaries across all ten SDK releases.
The supplied `MaturityQueue::range` gives the half-open iterator bounds
for each queue. Use it on the current block's state, since a newly
created redelegation can inherit a deadline that is already due. The
[keeper recordings](crates/store/tests/fixtures/queue-bounds.tsv) cover
all three iterators, including the maximum signed height.

Validator rank keys complement the operator address bytes after the length byte.
Delegation indexes in collections-era SDKs have a raw terminal delegator
address. SDK v0.46 writes only the primary delegation record.

Use `staking::completion_steps` for both unbonding and redelegation
records. A single pass preserves the order of due and surviving entries.
The v0.46 keeper checks only time. Later releases skip positive holds
and delete the ID index before each settlement, including zero balances.
The [keeper traces](crates/store/tests/fixtures/entries.tsv) distinguish
bank payments on withdrawal from balances reported for redelegation.

The validator comes first in a distribution starting-info key and last in
a staking delegation key. Reward history orders the period little-endian,
whereas slash events use big-endian height and period.

In the authz store, the granter precedes the grantee and the message type
URL. The feegrant store starts each allowance with the grantee. The two
queues use different prefixes and the same timestamp boundary for expiry
scans. Each application supplies the SDK time bytes and checks permissions.
For expired authorizations the SDK removes the queue key first, followed
by the primary keys in message order. Celestia's v0.50 and later forks
visit up to 200 rows per block. The v0.46 fork, Gaia and Osmosis visit
every expired row. Each row can name several messages.

For releases that mount the capability keeper, `cosmos-sdk-capability`
provides persistent owner keys, memory index keys and ordered owner
lookup. A key read from an iterator must carry exactly eight bytes after
the prefix. The keeper's legacy value decoder separately preserves its
empty and overlong input behavior. Applications decide which IBC modules
must own each capability and when to invalidate in-memory indexes.

## Running a CometBFT node

Gaia and Osmosis use the same implementation of the upstream CometBFT
v0.38 protocol. Applications can also use the checkpoint verifier alone.
The crates depend on the protocol and storage libraries in celestia-rs
and have no dependency on either application or its Wasm runtime.

| Crate | Responsibility |
| --- | --- |
| [`cosmos-sdk-comet-consensus`](crates/comet-consensus) | Runs the proposal, prevote and precommit rounds. The runner supplies timeouts, the signer, a write-ahead log and crash recovery. |
| [`cosmos-sdk-comet-execution`](crates/comet-execution) | Validates blocks, drives ABCI, manages the block and consensus stores, and replays missing heights during restart. |
| [`cosmos-sdk-comet-network`](crates/comet-network) | Connects peers, synchronizes blocks, exchanges votes and proposals, and handles the mempool and evidence. |
| [`cosmos-sdk-comet-rpc`](crates/comet-rpc) | Handles HTTP and WebSocket requests, subscriptions and indexing for the running node. |

Each chain implements `Application` and supplies its own signing keys,
network identity, transaction checks, ABCI queries and genesis or snapshot
state. During `finalize_block`, `BlockContext` supplies the actual block
and the previous and current validator sets for that height, including
when replaying after a crash. Each node sets `Config::node_version` to
the software name and release advertised to its peers. The upstream
transaction root, timestamp rules and block limits are specific to this
protocol. Celestia keeps its data availability rules and block format.

The offline tests compare rounds, restarts, execution, mempool behavior
and RPC answers against CometBFT v0.38.27 recordings. To exercise the
network over loopback, run the following from the SDK root with a checkout
of [CometBFT v0.38.27](https://github.com/cometbft/cometbft/tree/v0.38.27)
at `../cometbft`. The fixture creates disposable keys. Use a fresh run
directory and keep its contents private.

```sh
root=$PWD
cargo build --locked -p cosmos-sdk-comet-network --example validator
(
  cd ../cometbft &&
  GOWORK=off go build -mod=readonly -o "$root/target/go-validator" \
    "$root/crates/comet-network/testdata/validator.go"
)
bash crates/comet-network/testdata/mixed.sh \
  target/debug/examples/validator target/go-validator target/mixed
```

The example runs a small test application. Two Go and two Rust
validators must agree after individual restarts and a loss of quorum.
`discovery.sh` and `evidence.sh` take the same three arguments and
exercise peer discovery and evidence propagation with disposable nodes.
CI runs all three scenarios with the pinned CometBFT checkout. To run the
same suite locally, use `bash conformance/comet/network.sh ../cometbft`. It
uses loopback ports 29650–29655, 29660–29662 and 29670–29672 and removes
the generated keys and node state when it exits. The application
repositories have their own mixed tests for Hub and Osmosis transactions.

## Reading authenticated state

`cosmos-sdk-comet` follows consecutive signed headers from an independent
checkpoint. The caller supplies its chain ID, unbonding period, clock
drift and trusting period. The latter must be shorter than the unbonding
period. The verifier checks the block's part set, deterministic transaction
results and consensus parameters before changing its trusted height.
Events remain diagnostic. The adapter uses the standard CometBFT
transaction data root used by Gaia and Osmosis. Celestia's data
availability root and its block encoding stay with its own verifier.
The verifier and node crates use the same pinned `ctypes` revision.

For block sync, `Follower::trusted_block` returns the last signed header and
validator set. Replay can borrow the current set through
`Follower::trusted_validators` without copying the signed header or its
commit. `Verified::last_validators` holds the previous height's set for
the last commit. A failed advance preserves both the current header and
set. Proposer priorities remain unauthenticated. A node with its
own validator set can fetch `source::signed_header`, verify the commit, then
use `chain::signed_block` to get the checked block and its original parts.
`chain::data_hash` takes the full encoded bytes of each transaction.
Compare those roots with both Go applications using
`bash conformance/comet/compare.sh ../osmosis ../gaia`.

For a rate-limited archive, wrap the RPC client in
`cosmos_sdk_comet::source::Paced` and pass that same source to the
follower and proof queries. It spaces the start of each logical request,
including failed reads. A zero interval keeps requests immediate. The
transport retains its existing timeouts and retries.

For clients that only need state transitions, `Follower::for_replay`
omits events and sets validator proposer priorities to zero. When the
trusted header commits to the same validator set at the next height,
the follower reuses its keys and voting powers. An authenticated empty
results root removes the need for a block results request. All steps
still verify the adjacent header, commit, block and result root.
`Follower::for_network` continues to request the full RPC records.

`cosmos-sdk-query` accepts a CometBFT result source, a state height and
the app hash the caller authenticated in the following header. It checks
the ABCI response height, key and operation order before passing the
candidate value to the proof library. Missing values require a proof of
absence. An ordered reader can use `absence_proof` to access the same
authenticated gap without a second RPC call.

`store_root` authenticates a single store. For an application whose
committed stores are all IAVL trees, `store_roots` also rebuilds the app
hash to check the completeness of the given inventory. The RPC client,
trusted headers and choice of stores stay in the application.

## Commitment proofs

`cosmos-sdk-proofs` decodes the SDK's CometBFT proof operations and uses
the Rust `ics23` implementation to verify them. A single operation returns
a candidate root. `StoreProof::verify` checks the IAVL leaf or gap and its
store commitment against the app hash from the next trusted header.
`store_root` checks the outer commitment alone, including for empty stores.

The `commit` module builds the app hash from the complete set of store
roots. A client can verify one root at a time and then check that it
included every mounted store, without linking a database. A v0.46
memory store contributes an empty byte string. A persistent store
with no data contributes the 32-byte hash of empty input. The app
selects the participating stores for the height.

Tests include the [Go multistore vectors](https://github.com/celestiaorg/celestia-rs/blob/0391ebb7/conformance/fixtures/multistore/commit.json)
and the 39 roots from an Osmosis v33 snapshot at height 79,255,001.
The latter must rebuild the app hash from header 79,255,002.

For IBC, `verify_ibc_membership` accepts the standard pair of canonical
SDK proof specs. The application must still check the client, height,
channel, counterparty, proof delay and expected commitment. Applications
that support other proof specs retain their own verification paths.

The tests use [Go operation vectors](https://github.com/celestiaorg/celestia-rs/tree/0391ebb7/conformance/fixtures/ics23-proofs),
Cosmos Hub state at 34,498,702 and Osmosis state at 79,255,001. Packet
fixtures from Osmosis blocks 79,255,119, 79,255,124 and 79,255,125 use
the Noble, Injective and Cosmos Hub client consensus roots at the stated
proof heights.

## Classic IBC

`IbcGo::allows_inbound_packet_channel_state` checks the wire state for
`RecvPacket` and `WriteAcknowledgement`. Version 8 also accepts flushing
and flush-complete channels. Version 10 requires an open channel. Hosts
still check channel ownership, sequence, upgrades and proof state.
The [channel comparison](conformance/forward/channel) uses a real channel
store and stops each operation at the first check after the state gate.

The client ID format check is separate from parsing. `client::parse_identifier`
accepts the localhost sentinel and checks that the sequence fits in a u64.
Keep the original ID for store keys, including any leading zeroes.
`revision::parse_chain_id` returns zero for unversioned chains and an
error for overflow. `IbcGo::set_revision_number` preserves the signed
64-bit conversion in v8 and the unsigned conversion in v10.

After validating the signer, call `IbcGo::validate_recovery_ids` with both
original identifiers. In the keeper, check the subject status with
`IbcGo::check_recovery_subject` before looking up the substitute.
`IbcGo::check_recovery_substitute` calls the provided readers in keeper
order. v8 checks the heights before the substitute status and v10 checks
the status first. Each version stops at the first failure. The application
then runs its light client's update and emits the recovery event.

For a Tendermint client, `tendermint::status` reads the consensus timestamp
only when the frozen height is zero. An absent consensus state or a
timestamp at the expiry boundary gives `Expired`. Once the keeper admits a
substitution, use `tendermint::RecoveryState::recovered` to compare the
trust level, unbonding period, clock drift, proof specifications and
upgrade path. A matching subject keeps its deprecated flags and takes
the substitute's chain ID, latest height and trusting period. Copy the
consensus state and processing metadata before saving the updated client.

For a cached proposal, `RecoveryState::restore` checks those fields, runs
the subject status lookup and copies the consensus state before reading
the processed height and time. Discard all staged writes on error. A
`RestoreError::Source` propagates a host failure. A keeper rejection can
be recorded using `SubstituteError::keeper_log` for the host release.

`IbcGo::packet_attributes` emits the five classic packet operations in
keeper order. v8 includes the raw data and acknowledgement in addition
to their hex encodings. `events::Value::Raw` keeps those bytes intact.
Emit the module event next and apply Wasm reply sorting only when
delivering to a contract.

`IbcGo::validate_clients` checks ICS-02 parameter updates. Only v10
limits the list to 200 entries, before checking the wildcard or individual
names. Use `cosmos_sdk_ibc::client::is_allowed_client` to query the stored
list. A single `*` accepts every nonblank type. Explicit names match
exactly, including whitespace and case.

`IbcGo::validate_packet` checks classic packet identifiers, sequence,
timeout and data length in keeper order. Pass the original identifier
bytes in `packet::BasicPacket`. Host failures retain the bytes and
the field name for the chain's error format. Only ibc-go v10 applies
the 262,144-byte data limit here. A timeout with a nonzero revision
and zero height still counts as present in both versions.

`cosmos_sdk_ibc::replay::check_packet` checks the destination channel's
upgrade boundary, then reads the receipt or next receive sequence. A fresh
packet produces one raw store write on ordered and unordered channels.
Duplicates skip dispatch. The application owns proof verification, SDK
error mapping and the event cache. The [keeper comparisons](conformance/ibc)
exercise the same step through `RecvPacketReCheckTx` in all three apps.

`cosmos-sdk-ibc` builds ICS-24 store paths and ICS-07 iteration keys,
parses and orders ICS-02 heights by revision then block number and computes classic ICS-04
commitments and timeouts. The Tendermint helpers compare a verified header's
time with adjacent consensus states, classify updates after pruning and
produce ordered metadata writes. The application verifies the header,
loads the neighbors and handles conflicts at occupied heights.

Before checking a classic Merkle proof, pass the host to
`commitment::ProofArguments::validate`. Use `None` for non-membership and
`Some(value)` for membership, even when the supplied value is empty.
Version 8 checks for missing specifications before path length. Version
10 checks path length first. The helper returns the commitment code and
message context. The application still verifies the proof against the
trusted root.

For a pruning update, load the oldest consensus state. If its trusting
period has elapsed, including at the deadline, remove its records in
`ConsensusKeys::deletion_order`. Test for a duplicate after removing
those keys. The [Go traces](crates/ibc/tests/pruning.tsv) cover both
a duplicate of the removed state and an update at a later height.

Both channel and transfer codecs decode classic acknowledgements with
`acknowledgement::decode_json`. Borrow the result with `as_response()`.
A successful decode alone says nothing about canonical encoding.
Use `acknowledgement::Response::marshal_json` for the
transfer module's comparison with the original bytes. The channel uses
`Response::acknowledgement` with its ibc-go version. Keep nil results,
empty byte slices and missing response fields separate. The keeper
reports success for both result wrappers, even before validation.

The `acknowledgement` module encodes classic result and error bytes before
`packet::commit_acknowledgement`. The application chooses whether its
ABCI error acknowledgement carries just a code or both codespace and
code. Both constructors exist in ibc-go v8 and v10. Application-defined
error text follows the selected IBC release. The v8 JSON sort pass
replaces invalid UTF-8 with the replacement character. The v10 encoder
leaves the JSON escape in the committed bytes.

Call `IbcGo::validate_identifier` before building host paths. It checks
the original Go bytes in ICS-24 order. The client ID minimum is nine
bytes in v8 and four in v10. Both accept port IDs of 2 to 128 bytes,
including remote contract ports. The application must also match both
counterparty identifiers against the channel and verify the proof.

`tendermint::Delay` checks the time and block periods on packet proofs.
The time check runs first and each zero period skips its own store read.
The caller supplies processing metadata for the remote proof height and
the current height of the local chain. Equality at either bound is valid.
Both membership and non-membership checks in the three ibc-go builds
produce the [same metadata reads and delay outcomes](crates/ibc/tests/delays.tsv).
The proof itself still needs verification after the delay has elapsed.
Block delay conversion uses the [Go amd64 reference](crates/ibc/tests/blocks-amd64.tsv)
on all targets, including the out-of-range conversion at 2^64.

When an incoming transfer mints vouchers, `transfer::voucher::Voucher`
uses the selected IBC release for its trace key and value. It checks bank
metadata separately, preserves existing records and writes the Go bank
encoding when needed. Its symbol uses Go's one-character uppercase mapping.
Refunds and unescrow operations skip registration. The receiving application
owns the message cache and the subsequent mint and send.

For ICS-20, `IbcGo::V8.parse_denom` splits off
port and channel pairs, preserving slashes in the base denomination.
`IbcGo::V10` also recognizes client IDs such as `08-wasm-1369`.
Both return slices of the input. Use `validate_transfer_denom` to check
a packet and obtain its trace. The v8 keeper checks the last segment for
a blank name, while v10 checks the entire parsed base. For example,
`factory/alice/` fails the v8 check and passes the v10 check. The first
invalid hop retains its host error and the release-specific context.
The application supplies the SDK error codes and any local bank rules.

Enable the IBC crate's optional `sdk-math` feature to check all four
packet fields in one call. `validate_transfer_packet` parses the SDK amount,
checks the sender and receiver for blank values, then validates the trace.
It returns the positive `Int` for the keeper to reuse. The default wire
helpers still build without the standard library. The Go comparison covers
84 field combinations per application. It compares the stable text of the
nonpositive amount error and the parsed value separately because Go includes
a process address in that message.

Pass a validated decimal amount to `IbcGo::send_amount`. Ordinary sends
keep that amount. For the unbounded spend limit, v8 reads the total bank
balance and lets the bank enforce vesting. Version 10 reads the spendable
balance and rejects zero before sending. Use the resolved amount for the
packet and `SendAmount::event_amount` for the transfer event. Version 8
keeps the original limit in that event.

For a local SDK denomination, `transfer::voucher_hash` distinguishes a
native token from an IBC voucher. For a bare query hash, use
`transfer::parse_hex_hash`, which permits an empty input and checks hex
digits before length. `IbcGo::denom_key` adds the active store prefix
to the decoded bytes. The v8 trace index uses 0x02 and v10 stores its
structured denominations under 0x03.

Use `IbcGo::decode_packet_json` before validating incoming ICS-20 fields.
The v8 module codec reads one JSON value, keeps the last raw value of
each exact key, then checks fields in protobuf order. A final null
clears a previous value. The v10 decoder consumes the whole document
and applies each struct field in input order with Go case folding. Null
leaves string fields unchanged and clears a top-level packet interface.
Both decoders reject unknown fields. To include an error in an SDK log,
use `PacketJsonError::go_message` with the application's Go string
quoting routine. Validation, channel versions and middleware still belong
to the caller.

Choose the decoder by the Go call site as well as the linked release.
Both packet-forward versions call `ModuleCdc.UnmarshalJSON`, exposed as
`transfer::decode_module_json`. If that fails they pass the packet to
the next application. For hooks that call `json.Unmarshal` into a
concrete packet, `IbcGo::decode_packet_struct` accepts extra fields on
v8 and rejects them on v10. A top-level null yields an empty struct.

Use the selected release's `packet_bytes` for the JSON committed by ICS-20.
v8 sorts decoded JSON keys. v10 uses the protobuf field order.
`transfer::PacketData::marshal_json` also uses field order for middleware
such as Osmosis's callback hook that rewrites a packet on v8. All paths
omit empty fields. The input is borrowed and can contain raw Go bytes.

Packet forwarding can change independently of ibc-go. Resolve
`PacketForwardVersion::from_module` from the effective path and tag,
then select `cosmos_sdk_ibc::forward::MemoRules::for_release`. The
upstream v8.2.0 and v10.6.0 keepers remarshal the next field. The
v8.2.1-celestia replacement keeps the original bytes or the unquoted
string and checks numeric timeout bounds before conversion. Applications
own the activation height. For a full receive decision, resolve
`cosmos_sdk_ibc::forward::Middleware::for_modules` with the executing
binary's module versions. Its `on_recv` checks the memo and route
before any funds move. The IBC host tag supplies the source location
embedded in identifier errors. Unknown release pairs return `None`.
For a rejected route, pass the original error bytes to
`Middleware::error_acknowledgement`. The middleware chooses the error
text and the host encodes it for the channel. Outer application wrappers
can replace this response or emit additional events.

For a receive-only adapter, select `forward::ReceiveRules::for_modules`.
It also accepts Celestia's ibc-go v6.3.0 with packet-forward v6.1.2.
The v3.13.0 binary activates that pair at app versions 2 and 3 and
bypasses forwarding at version 1. The legacy driver keeps its own
transfer and refund logic. `Middleware::for_modules` still returns
`None` for this pair.

Applications that need a narrower replay policy can use `forward_field`
for the exact-key map check. Then call `MemoRules::decode_metadata`
on the same parsed object and source bytes. This second pass folds
field names, merges repeated objects and retains errors from marshaling
the next memo until the keeper actually needs it.

The [packet-forward comparison](conformance/forward) checks all four
receive paths. The shared forward module derives the intermediate receiver, builds
the refund key and handles the timeout and retry defaults. Its `marshal_next`
helper preserves the order of object keys, compacts embedded documents and
matches the Go middleware's treatment of primitive values. The caller keeps
its own account prefix and stores the source packet until acknowledgement.
After crediting the intermediate account, call `Middleware::forward_transfer`
with the local coin and resolved timeout. This borrows the selected route
and the next memo. The v10 keeper rejects nonrefundable transfers before
inspecting that memo. Use `ForwardMetadata::send_then_record` to save the
in-flight record under the assigned sequence only after a successful send.
`InFlight::encode_to_vec` writes the original packet into the store value
directly, preserving the original sender and both ends of the route.
On timeout, use `remaining_after_retry` to check the stored counter before
refund. Persist the returned counter only if sending succeeds. Pass the
timed-out packet's memo to `MemoRules::retry_next`. A decode error stops the
retry immediately. An encoding error is observed at transfer construction.
The Celestia fork preserves the original bytes.

After finding the original channel, use `Middleware::acknowledgement_disposition`
to decide whether to pass through the acknowledgement, refund, or credit
the recoverable account. Both v8 keepers turn a recovered failure into
a success using `Middleware::nonrefundable_failure_result`. The v10 keeper
rejects the nonrefundable flag even on a successful acknowledgement.

For a failed, refundable forward, pass the outgoing source, original
destination and expanded denomination to `Middleware::refund`. It selects
the bank token and determines whether to move escrow, burn it or mint
back to the original escrow account. `RefundAction::apply` orders the bank
calls and total escrow updates. The caller writes the original acknowledgement
after those effects succeed.

The [Go comparison](conformance/ibc) checks 16 client updates, 120 values, 49 transfer paths
and 44 pairs of JSON encodings against the Celestia, Gaia and Osmosis
module graphs. Another 66 cases check receiver and memo limits with `transfer::validate_destination`.
Select the IBC protocol
independently of the SDK release. The crate only handles classic IBC.

For outgoing transfers, `SendAction::from_v8_path` checks the full resolved
path. `SendAction::from_v10_hop` checks the first stored hop. An untraced
denomination like `transfer/channel-0/uatom` can therefore produce different
results on the two releases. Both return the destination escrow address
when the local chain backs the packet.

`IbcGo::check_send` runs the bank permission and sender checks in keeper
order. The v8 message server checks the bank first. The v10 transfer
keeper checks the sender before constructing the bank coin. Once the
channel, token and amount are resolved, call `SendAction::debit` in the
message cache. It funds escrow before increasing its total, or pays the
transfer module before burning the vouchers. Discard the cache on failure.
A burn error after a successful module payment maps to a Go panic.

For a timeout or failed acknowledgement, pass the packet's source and
original wire denomination to `IbcGo::refund_denom`. The keeper credits the
sender using the whole original trace. A burned voucher is minted again.
An escrowed token comes from the sending channel's balance. The Go
comparisons cover 100 refunds per application.

For an incoming classic transfer, `IbcGo::receive_denom` returns the
local denomination and selects voucher minting or a release from channel
escrow. A return removes exactly one hop. Other hops can remain, so the
local bank name can still be a voucher. The v8 keeper adjusts the wire
string before parsing. The v10 keeper edits an already parsed trace.

Use `transfer::credit::Credit` with the resulting action and `Flow::Receipt`
or `Flow::Refund`. Call `blocked` before registering a new voucher, then
run `execute` in the application's transaction cache. Supply the destination
port and channel for receipts and the source for refunds. The v8 transfer
keeper checks blocked recipients only on incoming escrow releases and
pays minted tokens with the bank module-to-account method. The v10 keeper
checks both flows, exempts its own address and pays directly from that
address. Applications keep bank policy, gas accounting, event encoding
and error recovery local.

## Coin denominations

`cosmos_sdk_types::coins::find` borrows the matching element in a sorted
slice. It takes the same branch at each midpoint as `sdk.Coins.Find` on
every supported release. Callers supply the denomination accessor and
choose how to handle missing entries.

`cosmos_sdk_types::coins::validate` checks a borrowed slice in wire order.
Supply the denomination accessor and the application's sign check. The
sign check runs only after the denomination and its position pass.
The empty list succeeds. Callers decide whether a message requires coins.
`CoinError::into_message` only needs the first coin's full text if its
amount fails the positivity check. The v0.46 SDK recognizes a repeated
denomination anywhere in the sorted prefix. A binary search on the first
descending entry preserves that result without a separate set.

Celestia and Gaia use the ASCII pattern from the SDK. The [Osmosis fork](https://github.com/osmosis-labs/cosmos-sdk/blob/v0.50.14-v30-osmo/types/coin.go)
also admits Unicode letters and decimal digits after the first ASCII
letter. The [Go string library](https://github.com/iqlusioninc/go-compat-rs/tree/main/crates/strings)
supplies the Unicode 15.0 letter and decimal digit predicates from Go
1.26. Combining marks, fractions and Roman numerals remain invalid.
Both policies count 3 to 128 bytes and compare unmodified UTF-8 bytes.

## Bank metadata

`cosmos_sdk_types::metadata::Metadata::validate` accepts borrowed units in
message order. It checks the base, display and unit denominations with
the selected SDK rules. It returns the first Go validation error, including
the ordering of exponent, duplicate and alias checks. This covers ordinary
bank metadata. `validate_genesis` adds the Celestia v12 exception for the
exact metadata emitted by ibc-go for a received voucher. The exception is
selected by `SdkVersion`, checks the trace, SHA-256 base, description, name,
symbol, unit and URI fields, and applies only during genesis validation.

`Record::compact_text` renders the bank's `Metadata.String()` event value.
It preserves the order of units and aliases, escapes non-ASCII text byte by
byte, and includes the trailing space used by Go. Event formatting runs
independently of validation.

Compare all 11 Go releases with
`bash conformance/bank/metadata.sh /path/to/celestia-rs/conformance /path/to/osmosis-v33.0.0 /path/to/gaia-v29.2.1 /path/to/celestia-app-v12`.

Compare the genesis-only IBC metadata exception with all pinned Go releases
using `bash conformance/bank/genesis.sh` with the same four paths.

## Token factory

Enable the `tokenfactory` feature of `cosmos-sdk-wasmd` for custom
contract messages. `tokenfactory::decode` checks every known branch and
selects the first populated binding in the Go plugin's order. The token
factory module version controls metadata on creation, metadata updates
and forced transfers. Hosts still check the sender and enabled operations,
run the keeper and build the contract reply. The Go comparison covers
both message schemas, duplicate fields and error text.

`tokenfactory::decode_query` preserves the original creator spelling for
`full_denom`. It maps the standalone plugin's `admin.denom` and Osmosis's
`denom_admin.subdenom` to `Query::Admin`. Only the standalone module
recognizes `metadata`, `denoms_by_creator` and `params`. Hosts meter the
store reads and construct their own replies and system errors.

The Hub and Osmosis share the `factory/{creator}/{subdenom}` format.
`cosmos-sdk-types` applies byte limits at creation and the selected SDK's
denomination rules to the complete string. Existing denominations split
after the creator and retain any further slashes in the subdenomination.
`cosmos-sdk-store` supplies the creator index and authority keys.
Select `TokenFactoryVersion` by the module that supplies the keeper.
`cosmos_sdk_types::tokenfactory::supply::execute` runs the message server's
checks and transfers in that release's order. The standalone module mints
before checking the recipient. Osmosis checks the recipient first. On a
burn the standalone keeper checks the capability for every named source.
Osmosis looks up the source text before decoding the address.

`cosmos_sdk_types::tokenfactory::register::execute` creates the denomination
and sequences the creation fee, gas charge, bank metadata, administrator and
creator index. Osmosis checks native supply before constructing the name,
always funds the community pool and rechecks metadata after payment. The
standalone keeper funds the community pool when enabled. Without that
capability it transfers the fee to the factory and burns it.

`cosmos_sdk_types::tokenfactory::authority` checks the stored administrator
for supply and metadata messages. Changing the administrator costs two
authority reads on Osmosis and one in the standalone module. The standalone
module checks its metadata capability before bank validation. Osmosis always
runs bank validation. Both authorize the base denomination from that record.

`cosmos_sdk_types::tokenfactory::force::Message` validates all three
addresses before the caller checks the coin. The keeper then checks
authority and reads registered module accounts in name order. Keep one
`force::Modules` per registration table. Osmosis checks both endpoints
against that table. The standalone module checks the source, then decodes
the destination and asks the bank whether it is blocked. Gaia disables
this capability, so its message server returns before the authority read.
The comparison covers both capability settings and the Osmosis keeper,
including address errors, lookup order and event attributes.

The application supplies the bank, permissions, account handling, events and
rollback. Compare both Go keepers with
`bash conformance/tokenfactory/check.sh /path/to/gaia-v29.2.1 /path/to/osmosis-v33.0.0`.

## Addresses

The shared `Codec::encode` formats SDK addresses. An empty account or
validator address produces an empty string. Raw `convert_and_encode`
writes the prefix and checksum even for an empty payload. The Wasm host
uses this raw encoder after applying its own verifier. The
[encoding fixtures](conformance/address/README.md) compare both paths.

The Bech32 decoders in `cosmos_sdk_types::address::bech32` take raw
bytes and a per-call prefix. `Codec::Sdk("osmo")` and
`Codec::Auth("cosmos")` use the default SDK length check of 1 to 255
decoded bytes. They preserve the two different error categories for a
prefix mismatch. For Go's `%v` output, `Error::sdk_diagnostic` selects
the SDK module and source line for length errors and auth prefix errors.
Plain error strings keep their existing meaning.
Applications with a custom verifier can use
`decode_and_convert` and check the returned prefix and bytes. The SDK
accepts encoded strings up to 1,023 bytes. `decode_to_base256` follows
btcutil's 90-byte limit and returns its original errors. See the
[Go comparison](conformance/address/README.md) for reference versions.

`cosmos_sdk_types::address::module` derives the 20-byte traditional
module account. `module_with_key` derives a 32-byte subaccount, even
when the single key is empty. The common [SDK derivation](https://github.com/cosmos/cosmos-sdk/blob/v0.53.9/types/address/hash.go)
is identical across the three forks. Each chain supplies the module and
key bytes. Additional keys use the previous address as the type passed
to `address::hash`. Several slices of one logical key can be hashed without
allocating a concatenated buffer. Applications handle address presentation.

`address::ModuleAccounts` pairs each chain's permissions with external
transfer rules. Build and retain the blocked address set once per active
module configuration. Gaia retains a retired module in that set.
Osmosis accepts transfers to `protorev`. Its token factory still treats
that address as a registered module. Use `registered_addresses` for that
check and `blocked_addresses` for the ordinary bank recipient policy.

Celestia v1 to v3 block every registered address, including governance.
The v4 to v6 bank maps use the Bech32 encoding of each module address
as another module name. `blocked_encoded_addresses_for` applies the
chain prefix before removing the plain receiver addresses. The adapter
selects the policy and active modules for the executing height.

The [comparison](conformance/address/modules) reads the public address
maps from the Celestia v1, v4, v5, v6 and v11 oracles and the Osmosis
v33.0.0 and Gaia v29.2.1 Go applications.
Each row records the raw address, registration flag and bank block flag.
Literal hex keys in Osmosis's map are outside the Bech32 bank lookup.

```sh
bash conformance/address/modules/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
```

`address::AddressSet` reads an embedded list through the application's
address decoder. It rejects an empty list, duplicate decoded addresses
and invalid lines. It stores 20-byte and 32-byte addresses separately.
Each application supplies its own lists, activation conditions and
transfer rules.

## Wasm contract iteration

`cosmos_sdk_store::wasmd::StorageRange` turns VM bounds into full
store keys. Open a snapshot that includes pending writes, charge
`GasConfig::seek` on the first entry (or the empty scan) and again
on each entry before moving past it. Use the full key size for gas.
`advance` checks the returned key, excludes it from the next lookup
and returns the suffix visible to the contract. The Go comparison
covers both directions, empty bounds, key extensions and writes
during iteration.

## Wasm runtime gas

`cosmos_sdk_wasmd::runtime::budget` converts the SDK meter's limit and
current consumption to a wasmvm limit. A depleted meter returns zero.
The two keepers use the same uint64 conversion but report different
errors if the product is smaller than the input. Select the executing
wasmd release independently of the SDK.

For each contract query, `runtime::subquery` supplies a fresh child
limit and charges the parent the child's full consumption, including
failed queries. The adapter isolates the child state and returns any
recovered panic as part of the child outcome.

Pass the raw response length to `runtime::response_gas` before decoding
the contract result. If the charge exceeds the VM limit, the caller
reports a deserialization error and retains the original internal gas.

After host calls have charged the meter, pass the remaining SDK gas
and the VM's internal usage to `runtime::charge`. Consume the resulting
SDK units first. If that succeeds and `at_limit` is set, the keeper
reports exhaustion without adding another unit. Applications retain
their own VM safety limits, transaction rollback and error reporting.

## Wasm host addresses

`cosmos-sdk-wasmd` selects the host release, verifier and account prefix
separately. Canonicalization accepts uppercase Bech32. Validation also
compares the original bytes with their lowercase encoding. Every call
returns both its result and the charge in VM gas.

| Host call | wasmd v0.54.12 | wasmd v0.60.11 |
| --- | ---: | ---: |
| Humanize | 700,000 | 700,000 |
| Canonicalize | 560,000 | 560,000 |
| Validate a decodable address | 1,260,000 | 1,260,000 |
| Validate when canonicalization fails | 1,260,000 | 560,000 |

Gaia uses the SDK default verifier. Osmosis v33 checks for 20 or 32
bytes and includes the rejected bytes in its length errors. The
[Go fixtures](conformance/wasmd/address/README.md) exercise the actual
keeper functions separately in the two checkouts.

## Wasm bank queries

`cosmos_sdk_wasmd::bank::single_coin` encodes a balance or supply.
`AllBalances` builds the array in keeper order. Its byte limit includes
the JSON envelope, separators and Go string escapes. Each push checks
the whole row before appending it. Propagate an error instead of returning
a partial balance list. The caller meters the underlying bank reads.

The [Go comparison](conformance/wasmd/README.md#bank-responses) covers
both supported wasmd versions, including a 481-coin account.

## Wasm delegation queries

`cosmos_sdk_wasmd::staking::all_delegations` preserves the SDK iteration
order, validates both stored addresses and emits the wasmvm JSON fields
in Go order. Each row performs a validator lookup. Callers bound or
meter the scan, load the bond denomination once after the scan, and
convert shares with `ExchangeRate::tokens_from_shares` before taking
the integer part. The decimal rounding can change that integer.

For a single delegation, the shared query reads the primary record,
validator, bond denomination, incoming redelegation index and rewards in
wasmd order. A missing primary record returns an empty object. A live
incoming redelegation makes the entire balance unavailable for another
move. Applications calculate rewards on a discarded state branch.

Run `bash conformance/wasmd/staking/generate.sh ../osmosis ../gaia`
to compare v0.54.12 and v0.60.11. Each input line gives a hex account,
a denomination and a list of operator, tokens, total shares and delegated
shares. Share values use the SDK's 18-place scaled integers. The final
line of the list cases uses six validator positions at Osmosis height
79,258,586. Single-position cases also supply the incoming redelegation
flag and the decimal rewards from the distribution keeper.

## Wasm errors

`cosmos_sdk_wasmd::errors` exposes the ABCI codespace and descriptions
that wasmd v0.54.12 and v0.60.11 share. A contract that returns an error
from execute or reply uses `EXECUTE_FAILED`. The host distinguishes this
case from VM failures and handles submessage replies before reporting the
transaction result. Unknown codes return `None`. Run
`bash conformance/wasmd/errors/generate.sh ../osmosis ../gaia`
to compare the registered errors with and without keeper context.

## Wasm submessages

`cosmos_sdk_wasmd::submessage::ReplyOn::after` determines whether to
continue, abort or call the parent for a completed child. Commit the
child's state and events only when `Action::commits()` returns true.
The parent handles a failed child on its original state. The application
still accounts for the work already spent.

Use `LimitedGas::select` before starting the child. If it selects a
separate meter, pass the raw child usage and `ChildExit` to
`LimitedGas::settle` with the parent's `TransactionGas::consume_deferred`.
A child that catches its own out-of-gas panic returns normally. Its raw
usage can exceed its allowance. If that charge exhausts the parent,
wasmd charges again during recovery and reports the final descriptor
and total.

`ReplyError` keeps the text of a top-level deterministic error. A wrapped
error exposes just its codespace and code. Keep host failures that stop
local replay outside this interface.

`ChildEvents::new` takes successful child events in emission order,
followed by any events returned by the messenger. It removes the SDK
`message` events. A Wasm child sorts attributes by key with a stable sort
and exposes the same events to the parent and its reply handler. For
other messages the parent sees the original attribute order and the
reply contains no events.

Run `bash conformance/wasmd/replies/generate.sh ../osmosis ../gaia`
to compare all four reply modes, cache and event visibility, reply
envelopes and error strings against both Go dispatchers.

## Compiled Wasm modules

The shared `events` module normalizes contract attributes and custom event
names. Measure raw event strings before trimming or adding the contract
address. Both releases share a single 100-byte allowance across an entire
response, including custom events. [Keeper fixtures](conformance/wasmd/events)
cover output order, error text, UTF-8 byte counts, and the separate reply
and emission charges.

After charging the original attributes, call
`cosmos_sdk_wasmd::events::emit_response` with a sink for SDK events.
A private manager can discard its output while retaining validation.
Both keepers emit the module event first and validate the custom events
as one group. If the group is invalid, none of its events are emitted.

`cosmos_sdk_wasmd::ModuleCache` keeps a fixed number of compiled modules
per host. Retain each returned handle until the VM exits. A miss evicts
the least recently used idle module before compilation. If all entries
are in use, the caller gets `Ok(None)` without running the loader. The
application chooses how to handle that condition and how much bytecode
to compile per block. Cache hits have no effect on contract gas or state.

## Numeric operations

`cosmos-sdk-math` supplies the SDK's `Int`, `Uint` and `LegacyDec` types.
They accept Go's protobuf custom type encodings and serialize as strings
in JSON. Fallible arithmetic returns a `MathError`. The checked division
error displays as `divide by zero`. Use `panic_message()` for the underlying
Go integer panic text in an application that reports a recovered panic.

The [Go fixture generator](https://github.com/celestiaorg/celestia-rs/tree/72a72f81466eddf1e15832c422040ae2e82bb297/conformance/mathvectors)
uses `cosmossdk.io/math` v1.5.3. The conformance test reads a gzip copy of
its vectors. Property tests check rounding against exact integer arithmetic.

`cosmos-sdk-math` uses `go-compat-big` to scan signed Go integer literals
and plain decimal digit strings. The SDK limits conversions to 320
significant digits, enough for the binary form of a `LegacyDec`. The
scanner separates invalid syntax from excess digits, including when
a valid prefix is followed by an invalid separator. The consuming type
applies its own bound and maps errors to the chain's wire text.

The library rounds signed or unsigned fixed-point products at 18 decimal
places for `LegacyDec` and 36 places for Osmosis `BigDec`. Halfway values
round to an even integer. The round-up variant uses the ceiling for both
signs. Both precisions use the same division rule. First divide with
twice the scale in the numerator and discard the remainder. Then round
the intermediate quotient to the selected precision. This order matters
for values that lie just beyond a halfway point.

## Snapshot imports

`cosmos-sdk-snapshots` accepts the store list, destination and trusted
height and app hash from the importing chain. The legacy Celestia SDK
emits snapshot format 2. The remaining releases emit format 3. The
application chooses the supported formats and decompression budget.

`cosmos_sdk_snapshots::wire` reads and writes SDK descriptors and
length-delimited protobuf items without linking an application or database.
It checks each numbered chunk, the hash of the concatenated chunks, the
zlib trailer and the optional duplicate Adler-32 used by Go. Read through
the final `Ok(None)` before trusting the stream. The descriptor alone
cannot authenticate the restored state.

The `cosmos-sdk-restore` adapter uses this format-3 reader and the IAVL
database from celestia-rs. Gaia and Osmosis
choose their own SDK revision, expected store inventory and cache
settings. The caller can enable RocksDB on the matching `kvdb` crate.

The input can be an unpacked directory or the original gzip-compressed
tar file produced by the SDK's `snapshots dump` command. The archive
reader expects `_snapshot` first and then each numbered chunk in order.
It accepts regular files, verifies both archive trailers and stages the
chunks in the private import directory. It never uses archive paths to
create files. Allow room for the numbered chunks and the new database.
The chunks are discarded before publication. The offline archive test uses
a six-chunk fixture packaged by the Cosmos SDK v0.53.9 dump command.

The adapter passes the decoded store boundaries, node counts and Wasm
extension payloads to `Stage` while importing the IAVL nodes. It checks
the computed commit with `finish`, reopens the database, and streams the
`wasm` and `08-wasm` code references through `Verified::check_code`.
Publication requires the exact set of code hashes and matching working
and persisted roots. The staged directory is private and is discarded
on failure. Atomic publication without replacement is supported on
Linux, Android and Apple platforms. Other targets return an error when
asked to publish. Local code reads recheck the digest and byte limits.

For format 3, `cosmos_sdk_restore::export::Source` pins the committed height
while a node continues processing blocks. It streams the IAVL records into
10 MB compressed chunks. The shared chunk writer also supports Celestia's
custom chunk size and computes per-file and full-stream digests as it writes. Each mounted Wasm extension gets one payload per
distinct code hash in sorted order. The writer and importer use the same
code reference parser and checked file reader. Cancellation, missing code
or a conflicting destination leaves the new dump unpublished. Applications
choose the snapshot directory, retention and network advertisement policy.

The shared state-sync adapter in `cosmos_sdk_restore::sync` lists published
dumps by height and checks individual chunks before serving them. Validate
an ABCI `Description` against the selected SDK version, then call
`Offer::receive` with the directory that holds numbered snapshots.
Each receiver has a private directory. An out-of-order, incorrectly sized or
corrupt chunk leaves its cursor unchanged for retries.

Call `Incoming::restore` with the height and app hash obtained from the
verified chain, the application's store list, a new database path and the
store options. Only a successful restore permits `Incoming::publish`
to advertise the dump by height. Publication never overwrites a snapshot
from another receiver. Applications retain control of database installation,
peer selection, retries and snapshot retention.

If a node stopped between publishing a dump and installing its database,
the application can check that the state is still empty and call
`Offer::resume` with the same offer. The receiver checks the existing
descriptor, validates the peer's chunk sequence and independently restores
the local files against the trusted root. A failed retry leaves every
published file in place.

## Verification

Run `cargo test --locked --workspace` to check the wire vectors and release
matrix. CI also checks formatting, Clippy, docs and the minimum Rust version.
The libraries do not need RPC access or a node to run their tests.

Licensed under Apache-2.0 or MIT. See [NOTICE](NOTICE) for attribution.
