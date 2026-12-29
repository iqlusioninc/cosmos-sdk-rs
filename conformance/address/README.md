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

## Encoding

From the shared Rust workspace, run the comparisons for all ten SDKs.

~~~sh
bash conformance/address/encode/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
cargo test --locked -p cosmos-sdk-types --test encode
~~~

Every driver compares the raw encoder and account string across six
application prefixes and sixteen input lengths. The newer SDKs also
check the x/auth address codec. The four columns hold prefix, length,
raw encoding and account text. A dash marks the empty string. The
Rust comparison also checks which lengths the default verifier accepts.

## Printable account errors

The default SDK verifier wraps address length errors with a source
location. Go's `%v` includes it while `err.Error()` omits it. The
[frame generator](frames/main.go) calls the Go account decoder for
each of the eleven SDK releases. The [auth codec](frames/codec/main.go)
also checks the wrapper location for a prefix mismatch on SDKs that
include that codec. Run from the workspace root with the
[recorded v12 application](../upgrade) as the fourth checkout.

```sh
bash conformance/address/frames/compare.sh ../celestia-rs/conformance ../osmosis ../gaia ../celestia-app
```
