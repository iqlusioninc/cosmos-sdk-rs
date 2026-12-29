# Packet-forward middleware

Run the following comparison from the workspace root.

```sh
bash conformance/forward/compare.sh \
  ../celestia-rs/conformance/v11-oracle ../osmosis ../gaia
```

The Celestia v11 and Osmosis v33.0.0 graphs select v8.2.0. Gaia selects
v10.6.0. The script checks the selected versions and runs each module's
receiver function, refund key builder and default duration. It decodes
the resulting account into bytes so the fixtures are independent of
a chain's Bech32 prefix. All three tables must agree.

The first row records the original spelling of the module and store and
the default duration in nanoseconds. The 21 receiver rows include empty,
non-ASCII, slash-containing and invalid UTF-8 sender bytes. The 24 key
rows use two ports, three channels and four sequence boundaries.

The `next` driver compares the `JSONObject` unmarshal and marshal cycle
through the three application module graphs. `forward-next.tsv` has 28
pairs of hex input and output. A dash denotes a marshal error. The
fixtures cover embedded documents, duplicate keys, nested arrays,
HTML escaping and numbers inside and outside the binary64 range.
The driver decodes `null` into a concrete `JSONObject`. When decoding a
`ForwardMetadata` struct, a null `Next` pointer skips forwarding a memo.
