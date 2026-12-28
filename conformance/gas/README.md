# Transaction gas conformance

The Go generator executes each charge, recovers the store's limit and
overflow errors and records the observable meter state. The offline
fixture includes exact limits, repeated charges after a failure and
integer overflow.

Run from a Go checkout with `shared` set to this repository's absolute
path. The checked inputs are Celestia's `conformance/antevectors` (store
v1.1.3-celestia.3), Gaia (v1.1.2) and Osmosis v33 (the v1.1.1 replacement
at v1.1.1-v0.50.11-v28-osmo-2).

```sh
GOWORK=off go run -mod=readonly "$shared/conformance/gas/main.go" > transaction.tsv
diff -u "$shared/crates/gas/tests/fixtures/transaction.tsv" transaction.tsv
GOWORK=off go run -mod=readonly "$shared/conformance/gas/main.go" matrix > matrix.tsv
COSMOS_GAS_MATRIX="$PWD/matrix.tsv" cargo test --manifest-path "$shared/Cargo.toml" \
  --locked -p cosmos-sdk-gas --test transaction
```

The first two columns are the limit (`-` for unlimited) and the operation
index. Each index zero starts a new meter. Subsequent fields give the
charge, outcome, consumed, capped and remaining gas, exhaustion and
whether the charge went past the limit. The extended matrix runs 2,903
operations. All three stores produced identical rows.

## Store charges

Run the store comparison from the shared workspace.

~~~sh
bash conformance/gas/compare.sh /path/to/celestia-rs/conformance /path/to/osmosis /path/to/gaia
~~~

The generator wraps a one-row Go memory store with the linked SDK's
gas store. It records each call to the meter and the point of the backing
store lookup. The fixture covers hits, misses, writes including empty
values, presence checks, deletion and forward, reverse and empty scans.
All ten SDK releases produce the same 18 rows. The legacy SDK imports
the store from its own module.
