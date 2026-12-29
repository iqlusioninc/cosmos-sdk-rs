# Go JSON conformance

The generator uses the Go standard library. Each tab-separated row records the operation, input bytes and output bytes. The two byte fields use hex so malformed UTF-8 survives the round trip.

- The `quote` cases run `json.Marshal(string(input))`.
- The `escape` cases run `json.HTMLEscape` on pre-encoded JSON, retaining whitespace, number spelling and duplicate keys.
- The `compact` cases use Go's marshaling of a raw JSON message, including invalid UTF-8 preserved inside a string.

The target Go 1.26 encoder emits a separate `�` escape for each invalid byte of a Go string. With the JSON v2 experiment enabled, the same input produces a literal replacement character. The generator checks its encoder before producing any rows.

Run this from the repository root to regenerate the offline cases.

```sh
GOWORK=off GOTOOLCHAIN=go1.26.10 GOEXPERIMENT=nojsonv2 go run conformance/json/main.go > crates/json/tests/fixtures/go.tsv
```

## Generic JSON numbers

The number generator marshals binary64 bit patterns with Go's
`encoding/json`. The fixture stores the input bits as hexadecimal
and the exact result, with a dash for a rejected non-finite number.
It covers signed zero, the smallest subnormal, integer precision,
shortest-decimal ties, the exponent boundaries and adjacent values.

~~~sh
GOWORK=off GOTOOLCHAIN=go1.26.10 GOEXPERIMENT=nojsonv2 go run conformance/json/float/main.go > crates/json/tests/fixtures/float.tsv
cargo test --locked -p cosmos-sdk-json --test float
~~~

For a larger deterministic comparison, keep generated output in the
workspace target directory.

~~~sh
mkdir -p target
GOWORK=off GOTOOLCHAIN=go1.26.10 GOEXPERIMENT=nojsonv2 go run conformance/json/float/main.go -extra 250000 > target/float.tsv
COSMOS_SDK_JSON_FLOAT_CASES="$PWD/target/float.tsv" cargo test --locked -p cosmos-sdk-json --test float
~~~
