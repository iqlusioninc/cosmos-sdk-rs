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
