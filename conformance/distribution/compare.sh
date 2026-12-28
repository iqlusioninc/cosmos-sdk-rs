#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}"; do
    work="$root/target/distribution-vectors/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/distribution/main.go" "$work/"
    cp "$root/conformance/distribution/$keeper" "$work/"
    (
        cd "$work"
        go run -p 3 -mod=readonly main.go keeper.go >periods.tsv
    )
    test "$(wc -l <"$work/periods.tsv")" -eq 25
    echo "$version produced 25 period changes"
done
v=target/distribution-vectors
for project in legacy v4 v5 v6 v7 v8 v9; do
    cmp "$v/$project/periods.tsv" "$v/osmosis/periods.tsv"
done
# Share inputs, ratios and period numbers. Only the failure mode and
# ordered writes differ across the three groups of SDK releases.
paste "$v/osmosis/periods.tsv" "$v/celestia/periods.tsv" "$v/gaia/periods.tsv" |
    awk -F '\t' '
    BEGIN { OFS="\t" }
    NF!=27 { exit 1 }
    {
        for (i=1; i<=9; i++) {
            if (i==6 || i==7) continue
            if ($i!=$(i+9) || $i!=$(i+18)) exit 1
        }
        print $1,$2,$3,$4,$5,$6,$7,$15,$16,$24,$25,$8,$9
    }' >"$v/periods.tsv"
cmp "$v/periods.tsv" crates/coins/tests/fixtures/periods.tsv
