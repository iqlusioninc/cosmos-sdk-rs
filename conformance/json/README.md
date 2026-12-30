# JSON compatibility

The SDK re-exports the byte codec, scanner, value tree and number formatting
from [go-compat-json](https://github.com/iqlusioninc/go-compat-rs/tree/f609f5c61109a47cd678ce3466c472535f5ee168/conformance/json).
Its reference programs and checked-in rows now live alongside that library.
Governance metadata and host projections with SDK integer rules are checked here.

## Struct projections

Go's `json.Unmarshal` reads duplicate members into the same destination.
These cases compare merged fields, slice reuse, nulls, raw bytes and
diagnostics, including the first type error saved as decoding continues.
Quoted integer cases also check when a malformed inner string must stop
decoding immediately and when a mismatched field lets decoding continue.
The recorder exports byte slices in base64 and nil item lists as empty
lists to match the host projection.

```sh
GOEXPERIMENT=nojsonv2 go run conformance/json/structs/main.go | cmp - crates/json/tests/fixtures/structs.tsv
cargo test --locked -p cosmos-sdk-json --features structs --test structs
```
