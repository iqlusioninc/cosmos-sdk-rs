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
