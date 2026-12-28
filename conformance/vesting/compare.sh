#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
out="$root/target/vesting-vectors"
for project in "${sdk_projects[@]}"; do
    work="$out/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/vesting/main.go" "$work/"
    (
        cd "$work"
        go build -p 3 -mod=readonly -o vectors main.go
        ./vectors >accounts.tsv
        ./vectors refunds >refunds.tsv
        test "$(wc -l <refunds.tsv)" -eq 5
        test "$(wc -l <accounts.tsv)" -eq 432
    )
    echo "$version produced 432 vesting traces and 5 ordered refunds"
done
for project in v4 v5 v6 v7 v8 v9; do
    cmp "$out/$project/accounts.tsv" "$out/celestia/accounts.tsv"
done
for project in legacy gaia; do
    cmp "$out/$project/accounts.tsv" "$out/osmosis/accounts.tsv"
done
# Only the reward update, the last column, may differ.
cmp <(cut -f1-14 "$out/celestia/accounts.tsv") <(cut -f1-14 "$out/osmosis/accounts.tsv")
paste "$out/osmosis/accounts.tsv" <(cut -f15 "$out/celestia/accounts.tsv") >"$out/accounts.tsv"
cmp "$out/accounts.tsv" crates/coins/tests/fixtures/vesting.tsv

for project in "${sdk_projects[@]}"; do
    cmp "$out/$project/refunds.tsv" "$out/osmosis/refunds.tsv"
done
cmp "$out/osmosis/refunds.tsv" crates/coins/tests/fixtures/refunds.tsv
