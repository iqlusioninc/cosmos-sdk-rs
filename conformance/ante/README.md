# Transaction timeouts and memo validation

From the workspace root with the Celestia, Osmosis v33.0.0 and Gaia sources
available, run

```sh
bash conformance/ante/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
cargo test --locked -p cosmos-sdk-types --test tx
```

The driver checks the selected SDK module in each Go dependency graph. It
uses local copies under `target/ante-vectors`. Celestia has no separate v7
oracle, so the driver selects the v7 SDK tag in its copy of v8. The oldest
version has its own keeper adapter because it uses an SDK context.

For each of the ten releases the driver runs 144 cases through the Go
decorators. The callback for the account keeper counts parameter reads,
including on an empty memo. Height cases exercise disabled timeouts,
equality, a negative header and integer boundaries. Timestamp cases
compare against 100 seconds and 5 nanoseconds after the Unix epoch. The
three phases distinguish current block, ordinary CheckTx and initial
block CheckTx.

The script checks which columns are identical before reducing the
tables to one fixture. Height and timestamp rows give the phase, two
inputs and the rejection flags for pre-v0.53 and v0.53. Memo rows give
the hex bytes, allowed length, modern and v0.46 read counts, and the
common rejection flag. The Rust test expands these rows for each SDK.

The `accounts` driver invokes each SDK's account keeper on a recording
store, including the v0.46 keeper through its `sdk.Context`. It crosses
ten possible collections values with nine legacy values. The first two
columns use hexadecimal bytes, `-` for absence and `empty` for a present
empty slice. The remaining columns give the allocated number (or
`invalid` if the keeper panicked) and the ordered reads and writes.
The script compares the modern Celestia and Gaia traces before checking
the three distinct tables in `crates/store/tests/fixtures`.

The other 36 cases per release exercise `SetAccount` and `RemoveAccount`
on an empty store or a real Go base account. Each row lists the operation,
old number (-1 for missing), supplied number, occupied index flag, outcome
and ordered store calls. The account encoding is opaque to the helper,
so `account` stands for the primary value. Number index values use the
actual address bytes. Only known uniqueness and missing-record failures
are recorded. Unexpected panics stop the driver.

## Ante gas

```sh
bash conformance/ante/gas/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
cargo test --locked -p cosmos-sdk-gas --test ante
```

The gas driver runs `DefaultSigVerificationGasConsumer` for Ed25519,
secp256k1 and secp256r1 at four cost settings. Each row includes the
charged amount and descriptor plus the rejection flags for the forks and
upstream v0.53.9. The driver also calls `ConsumeTxSizeGasDecorator` with
a missing signature for two single keys and a multisig. The 27 size rows
per release include the Amino key length, multisig flag, signature limit,
rate, transaction length, base charge and simulation charge. Rates and
limits include zero and the maximum uint64 value. The caller still owns
the choice of rate and key for chain-specific decorators.
