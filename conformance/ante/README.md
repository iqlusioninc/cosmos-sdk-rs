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
