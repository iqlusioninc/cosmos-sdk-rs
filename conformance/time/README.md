# Go time and protobuf JSON

The offline Rust test in `crates/types/tests/protobuf_time.rs` checks
the Go parser, error text, duration display and JSON strings for
`google.protobuf.Timestamp` and `google.protobuf.Duration`.

Run the generator from a checkout that pins Cosmos gogoproto. With
`shared` set to the absolute path of this repository, the following works
in both Gaia (gogoproto v1.7.2) and Osmosis v33.0.0 (v1.7.0).

```sh
GOWORK=off go run -mod=readonly "$shared/conformance/time/main.go" > time.tsv
diff -u "$shared/crates/types/tests/fixtures/time.tsv" time.tsv
```

The tab-separated rows have seven forms.

- `add` checks normalization of fractional nanoseconds, including negative
  values, before and after addition of a signed nanosecond duration.
- `sub` gives the durations from the Unix epoch and back. Both ends of
  the signed duration range have saturation cases.

- `timestamp` checks the calendar and nanosecond bounds, the first
  validation error and the round trip through Go time for valid pairs.
  The JSON marshaler separately accepts dates outside these bounds.
- `convert` gives protobuf seconds, nanos and either the signed Go
  nanosecond count or the first conversion error. The generator also
  checks the reverse conversion for each accepted value.
- `json` gives Unix seconds, nanoseconds and the two JSON strings.
  Each invalid field pair produces the word `invalid` for that column.
- `parse` gives hex input bytes, nanoseconds and Go's formatted duration.
- `error` gives hex input bytes and the precise parser error text.
