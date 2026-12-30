# Bank conformance

The Rust tests in `crates/coins/tests/bank.rs` replay 33 small calls against
the checked-in Go results. They run offline. The first line of each file
records the SDK module and tag from the linked Go binary, including any
replacement. The test checks that identity before choosing the Rust profile.

## Regenerate

Set `shared` to the absolute path of this repository. Run each command in
the corresponding chain's Go module, with that release's dependency
replacements and sums in effect. Use a Go toolchain supported by the
module. Local SDK replacements without a tag are rejected.

| Chain | Linked SDK | Source file |
| --- | --- | --- |
| Celestia | `github.com/celestiaorg/cosmos-sdk@v0.52.12` | `standard.go` |
| Gaia | `github.com/cosmos/cosmos-sdk@v0.53.9` | `standard.go` |
| Osmosis | `github.com/osmosis-labs/cosmos-sdk@v0.50.14-v30-osmo` | `osmosis.go` |

```sh
chain=celestia  # or gaia or osmosis
generator="$shared/conformance/bank"
hooks=standard
if [ "$chain" = osmosis ]; then hooks=osmosis; fi
GOWORK=off go run -mod=readonly "$generator/main.go" "$generator/$hooks.go" > "bank-$chain.tsv"
diff -u "$shared/crates/coins/tests/fixtures/bank-$chain.tsv" "bank-$chain.tsv"
```

## Read a row

Each case starts with 64 units at address 5. A send pays the watched
address. A redirect pays address 10, whose balance is then reported
instead. A multi-send pays one unit to each of 1, 2, 3, 4 and 1 in order.
The stop scenario fails a restriction at address 3. The block scenario
fails the blocking hook where the fork supports it. Balances are observed
in the keeper cache before transaction rollback, even on failure.

The trace interleaves SDK events and calls to the instrumented account
keeper, restriction and hooks. A suffix gives the address number.

| Symbol | Observation |
| --- | --- |
| B, H | Blocking and tracking hooks |
| R | Send restriction |
| A | Account existence check |
| D, C | Coin spent and received events |
| T, U | Transfer with lowercase or uppercase recipient |
| M | Message event |

## Supply queries

Run `bash conformance/bank/supply.sh CELESTIA_CONFORMANCE OSMOSIS GAIA` from the
workspace root, passing the Celestia conformance directory and the two Go
module directories. This compares nine states per chain, reading the same
bank both through `GetSupply` and the gRPC `SupplyOf` handler. The Osmosis
query reads the signed offset under decimal prefix 88. All cases seed the
retired prefix `0x88` to catch a mistaken lookup. Raw supply remains the
value used for token accounting and native Wasm queries.

## Locked balances

Run `bash conformance/bank/debit.sh ../celestia-rs/conformance ../osmosis ../gaia`
from the workspace root. The comparison submits one-denomination sends
with and without permanent locks to all ten Go keepers. It checks the
remaining balance and the returned error, including legacy panic recovery.
The last column records the spendable amount before sending. Modern keepers
use `SpendableCoin`. SDK v0.46 predates that query, so the fixture calls
`Coin.SubAmount` with the keeper's balance and locked coins.

## Module supply

Run `bash conformance/bank/module.sh ../celestia-rs/conformance ../osmosis ../gaia`
to compare the Rust fixtures with the ten linked bank keepers. Each
case starts with a fresh module account. The tests call the real
`MintCoins` and `BurnCoins` methods, then read the raw supply key.
They cover absent keys, ordinary changes, deletion, arithmetic overflow
and the release-specific panic text for a negative coin. A separate
offset key checks that these paths leave the Osmosis offset intact.

The module comparison also runs 28 send-policy checks per release. It
records each metered Get (`G`) and Has (`H`) and the first disabled
denomination (`-` if permitted). Repeated denominations test the keeper
in isolation. Supply and send fixtures can include the Celestia v12
dependency graph by passing its module directory as a fourth argument.

The same command runs `validate/main.go` on 31 unsanitized coin lists
per SDK. It compares the first validation error or recovered nil-amount
panic. The v0.46 SDK recognizes duplicates anywhere in the sorted prefix.
Osmosis accepts Unicode letters and decimal digits after the first byte.
Other releases share the standard fixture.

The 32 `NewCoins` comparisons cover removal of zero amounts before
validation, sorting, duplicate and negative entries, and the exact
diagnostic for the resulting coin set. Each row also passes the original
payment to `SafeSub` and compares the result and negative flag or panic.
Osmosis has a separate fixture for
its Unicode denominations. The other SDKs use the same expected results.

The 24 `Coins.Add` comparisons exercise ordered pairs, duplicate entries,
zero and negative balances, descending denominations and overflow before
cancellation. The 16 `SafeSub` comparisons use normalized payments,
checking both the difference and the negative flag. Every SDK uses
the same expected results.

The same run checks `sdk.Coins.Find` against ten denominations on each
of 19 slices. Each matching amount gives the original position starting
at one. Zero means no match. Repeated and out-of-order denominations
make the SDK's choice of midpoint observable. For each valid query we
also check that decimal coins select the same entry. Earlier versions
validate the query denomination inside the decimal lookup.

The command also runs the SDK's multi-send validator on 20 messages per
version. Each TSV row records input rows, output rows and the first error,
recovered panic or success. Cases cover count precedence, repeated
denominations across outputs, large amounts, unequal sums and v0.46's
pairwise comparison of sorted denominations. Each party has valid coins
and an address so the fixtures isolate count and total checks.

The comparison generator pairs 16 lists in both directions. Each of the
256 rows records the original arguments and five SDK results in order,
`DenomsSubsetOf`, `IsAllGT`, `IsAllGTE`, `IsAnyGT` and `IsAnyGTE`. The
inputs have valid denominations and include empty lists, missing and
zero balances, negative amounts, repeated names and unsorted entries.
The generator passes them directly to the SDK to preserve lookup order.

The module comparison calls `DelegateCoins` and `UndelegateCoins` on the
bank keeper. Each row in `stake.tsv` or `stake-osmosis.tsv` records
direction, scenario, success, ordered account reads, hooks and events,
then the delegator and module balances. Read these balances before
discarding the cached context. A missing delegator leaves a debit in
this context. Only the refund has already emitted a spent event.

## Native bank reads

Run `bash conformance/bank/reads.sh CELESTIA_CONFORMANCE OSMOSIS GAIA`
from the workspace root. Each keeper reads committed test data with a
fresh gas meter per query. The rows record SDK, address length, balance
count, then each result and gas consumed for `GetBalance`, `GetSupply`
and `GetAllBalances`. The account can have zero to three balances,
including a legacy encoded coin. Another account and a signed supply
offset share the store. The Rust tests compare the complete results,
including the raw byte costs of the legacy entry and the order of coins.
