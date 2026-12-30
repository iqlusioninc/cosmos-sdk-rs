#!/usr/bin/env bash
# Compare x/bank genesis metadata validation across pinned SDK releases.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}" v12; do
    work="$root/target/bank-genesis/$project"
    sdk_module "$project" "$work" "$@"
    (
        cd "$work"
        go run -p 3 -mod=readonly "$root/conformance/bank/genesis/main.go" >genesis.tsv
    )
    test "$(wc -l <"$work/genesis.tsv")" -eq 23
    fixture=bank-genesis.tsv
    if [[ "$project" == v12 ]]; then fixture=bank-genesis-v12.tsv; fi
    diff -u "$root/crates/types/tests/fixtures/$fixture" "$work/genesis.tsv"
done
