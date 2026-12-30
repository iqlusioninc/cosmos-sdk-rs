#!/usr/bin/env bash
# Compare transfer bank calls and escrow totals across all four app modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
src="$root/conformance/ibc/credits"
for project in celestia osmosis gaia v12; do
    work="$root/target/credits/$project"
    sdk_module "$project" "$work" "$@"
    version=v8
    if [[ "$project" == gaia ]]; then version=v10; fi
    (
        cd "$work"
        go run -p 3 -mod=readonly "$src/main.go" "$src/$version.go" \
            "$src/debits.go" "$src/debits-$version.go" >credits.tsv
    )
    test "$(wc -l <"$work/credits.tsv")" -eq 19
    diff -u "$root/crates/ibc/tests/credits-$version.tsv" "$work/credits.tsv"
    test "$(wc -l <"$work/debits.tsv")" -eq 16
    diff -u "$root/crates/ibc/tests/debits-$version.tsv" "$work/debits.tsv"
done
