# Bank authorization conformance

Run `compare.sh` from the shared workspace with the Celestia v11 oracle,
Osmosis v33 and Gaia v29 Go module directories. The script copies the
three pinned module graphs to the SDK target and runs each bank keeper's
`SendAuthorization.Accept` against the same 108 inputs.

```sh
bash conformance/authz/compare.sh \
    ../celestia-rs/conformance/v11-oracle ../osmosis ../gaia
cargo test --locked -p cosmos-sdk-coins --test authorization
```

Columns are the stored limit, transfer amount, allow list, recipient,
decision, updated limit and gas consumed. Each input uses one or two
token types. The cases cover an empty list, repeated entries, early
and late matches, missing tokens, partial and complete spends, and a
stored limit with a repeated denomination. Recipient strings are labels
because this keeper method compares them directly. The application
validates account addresses and normalizes payment coins separately.

## Expiration during BeginBlock

Run the additional comparison from the workspace root with three local
checkouts. The Celestia argument is its conformance directory.

```sh
bash conformance/authz/prune/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
```

Each of the ten SDK revisions runs its real authz BeginBlock hook over
an ordered in-memory queue. The adapter checks the iterator bounds and
each deletion against the queue key and the expected primary keys.
An entry with exactly the block timestamp and one in the future remain.
The fixtures record expired rows, deleted rows and total deletes.
The Rust test also checks the first-error behavior of the store callback.
