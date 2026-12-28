# Fee grant checks

From the workspace root, run

```sh
bash conformance/feegrant/compare.sh \
  ../celestia-rs/conformance/v11-oracle ../osmosis ../gaia
```

Use the Celestia v11, Osmosis v33.0.0 and Gaia module graphs. The script
copies the manifests into the ignored target directory, verifies the selected
feegrant versions and compares their outputs with the checked-in table.
The Osmosis and Celestia graphs select v0.1.1. Gaia selects v0.2.0. The
comparison is at module level and makes no assumption about which modules
an application registers.

The first 294 rows record the allowed types, requested types, gas limit,
decision and gas consumed by a filtered allowance with an unrestricted
basic grant. Cases include repeated entries, early refusal and gas exhaustion
during each phase. The final 64 rows compare periodic limits with validated
basic limits. Each letter represents the suffix of a denomination beginning
with `utoken`. A blank basic column represents a nil spend limit.
