# Fee grant checks

From the workspace root, run

```sh
bash conformance/feegrant/compare.sh \
  ../celestia-rs/conformance ../osmosis ../gaia
```

The release matrix uses all ten SDK pins. The legacy Celestia keeper
ships inside the SDK. The others use standalone feegrant v0.1.1 or
v0.2.0. The script verifies the SDK and feegrant modules and runs the
same comparisons from a disposable copy of each module graph. For
Celestia v7 it selects the v7 SDK in a copy of the v8 oracle.

The first 294 rows record the allowed types, requested types, gas limit,
decision and gas consumed by a filtered allowance with an unrestricted
basic grant. Cases include repeated entries, early refusal and gas exhaustion
during each phase. The final 64 rows compare periodic limits with validated
basic limits. Each letter represents the suffix of a denomination beginning
with `utoken`. A blank basic column represents a nil spend limit.

The second table exercises the modules' `Accept` methods for 90 basic
and 210 periodic payments. A dash in the limit column means nil. The
word `empty` means an explicitly allocated empty list. Each letter
contributes one unit of its denomination. Balances show the amounts of
`utokena` and `utokenb` in order, including changes before an error.
All times are nanoseconds since the Unix epoch. A period lasts 10 ns
and resets at 100 ns. The comparison uses the standalone module in
the Osmosis graph. Its v33 ante handler passes no fee grant keeper.
