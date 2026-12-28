# Wasmd address host calls

The reference generator compiles each selected keeper's unmodified
`api.go` alongside a test in the same Go package, so the test can call
the three host functions directly. It copies sources to a private work
directory and leaves the module cache alone. Osmosis configures its
application verifier with `params.SetAddressPrefixes`. Gaia uses the
default SDK verifier and the Cosmos Hub account prefix.

From an Osmosis v33 or Gaia checkout, set `shared` to this repository's
absolute path and `chain` to `osmosis` or `gaia`. Use a fresh directory
for each application.

```sh
work="$(mktemp -d "$HOME/wasmd-check.XXXXXXXX")"
bash "$shared/conformance/wasmd/address/generate.sh" "$work" "$chain"
diff -u "$shared/crates/wasmd/tests/fixtures/$chain.tsv" "$work/$chain.tsv"
```

The tab-separated fields are operation, input bytes, output bytes, error
bytes and VM gas. The three byte fields use hexadecimal. Empty fields
are meaningful. The two checked releases are v0.54.12 for Osmosis v33
and v0.60.11 for Gaia. Each runs 100 cases covering malformed strings,
empty and oversized addresses, prefix mismatches and normalization.
