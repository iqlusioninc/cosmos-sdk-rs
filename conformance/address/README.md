# Address conformance

`main.go` compares the Go SDK Bech32 decoder, btcutil's base-256 decoder,
the SDK account parser and the auth address codec. It fixes the expected
prefix to `cosmos` to exercise both correct and incorrect prefixes. Input
and error strings use hexadecimal to retain individual bytes. Each row
holds an input followed by the four results in that order.

Generate the fixture from a Go application checkout with `shared` set
to this repository's absolute path. Run the last command in the Rust
workspace. The Celestia antevectors module (SDK v0.52.12), Osmosis v33
(v0.50.14-v30-osmo) and Gaia (v0.53.9) use cosmos/btcutil v1.0.5 and
agree on all 1,270 rows of the extended comparison.

```sh
GOWORK=off go run -mod=readonly "$shared/conformance/address/main.go" > address.tsv
diff -u "$shared/crates/types/tests/fixtures/address.tsv" address.tsv
GOWORK=off go run -mod=readonly "$shared/conformance/address/main.go" matrix > matrix.tsv
export COSMOS_ADDRESS_MATRIX="$PWD/matrix.tsv"
cd "$shared"
cargo test --locked -p cosmos-sdk-types --test bech32
```

The offline suite uses the 75 fixed cases. The matrix adds byte lengths
through 635, uppercase forms and individual byte changes at every position
of a 20-byte account's Bech32 representation.
