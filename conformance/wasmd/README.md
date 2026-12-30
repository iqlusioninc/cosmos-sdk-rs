# wasmd store keys

The offline fixture records the common layout in wasmd v0.54.12
(Osmosis v33) and v0.60.11 (Gaia). The two modules generate identical
bytes for the cases covered here. The chain selects its own wasmd version
independently of its Cosmos SDK version.

Run this in either Go checkout with `shared` set to the absolute path of
this repository.

```sh
GOWORK=off go run -mod=readonly "$shared/conformance/wasmd/main.go" > wasmd.tsv
diff -u "$shared/crates/store/tests/fixtures/wasmd.tsv" wasmd.tsv
```

Each row starts with a decimal code ID, a contract and a creator. The
remaining fields are hex values for the Go code key, contract metadata,
storage prefix, pinned code, transaction counter key, history prefix,
history item, absolute position and both secondary index prefixes and
entries. The position uses the code ID for the height and its bitwise
complement for the transaction index. Counter values have separate
boundary tests in `crates/store/tests/wasmd.rs`.

## Bank responses

Run `bash conformance/wasmd/bank/generate.sh ../osmosis ../gaia` from
the SDK workspace. It checks the two wasmd versions before calling
`keeper.BankQuerier` with a mock bank. Each line records the query kind,
the number of coins and the raw JSON. Single-denomination cases include
the hex-encoded denomination in the first column. Invalid UTF-8 and
special characters exercise serialization independently of SDK validation.
The Rust tests check each list at its exact encoded size and one byte below.

## Submessage gas

The replies generator also checks 52 submessage dispatches in each Go
keeper. The columns in `submessage-gas.tsv` give the parent limit and
prior consumption, requested child limit, call behavior, whether the
keeper installed a separate meter, gas spent by the child, actual
parent charge, its descriptor and the final outcome. A dash denotes an
infinite parent or an absent child limit. An early out-of-gas panic
tests charging the full allowance even if the child spent less.

The eight `submessage-recovered.tsv` cases use a messenger that catches
its own out-of-gas panic and returns an error. Compare the raw and
limit-capped parent totals, their increments, and the final descriptor.
When billing raw usage exhausts the parent, the deferred handler also
charges the requested limit. The shared-parent cases have no settlement.

## Runtime gas

Run `bash conformance/wasmd/replies/generate.sh ../osmosis ../gaia` from
the SDK root. The script builds the selected keeper sources under
`target` to reach the internal runtime functions. Each release supplies
21 rows for finite and infinite meters, rounding, exact and excessive
charges, and the uint64 conversion boundary.

Each TSV row records the infinite flag, SDK limit, prior consumption,
internal VM gas used, returned VM budget, conversion outcome, final SDK
consumption and settlement outcome. Conversion and settlement run
independently on the same meter, even if conversion panics. The error
columns record the recovered Go type and its descriptor.

The same script runs `QueryHandler.Query` with a metered plugin on
each keeper. The 13 rows in `query.tsv` give the parent limit and prior
consumption, VM allowance, plugin cost and rejection flag, child limit,
final parent consumption and recovered panic. A returned plugin error
with no panic counts as `ok` in the last column. The Go test also
checks that the plugin sees an empty meter and no child cache commits.

The 14 rows in `response.tsv` call wasmvm's `DeserializeResponse`
with the keeper's JSON cost. Each row records the VM limit, initial
internal gas, external gas, result size in bytes, whether the charge
fits and final internal gas. A charge can fit even if JSON decoding
later fails. Both bindings must agree on every column.

The script also compares 32 scans per keeper in `scan.tsv`. The VM
adapter reads a prefix over a metered SDK cache. Each row gives the
contract address length, start and end in hex (`-` means omitted),
reverse flag, initial gas and the sequence of key, value and cumulative
gas after each step. An empty sequence is `-`. Pending writes before
opening the iterator are visible. A later update, insertion and deletion
leave the open iterator unchanged.
