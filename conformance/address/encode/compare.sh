#!/usr/bin/env bash
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}"; do
    work="$root/target/address-encoding/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/address/encode/main.go" "$root/conformance/address/encode/$keeper" "$work/"
    (
        cd "$work"
        go run -p 3 -mod=readonly main.go keeper.go >encode.tsv
    )
    test "$(wc -l <"$work/encode.tsv")" -eq 96
    echo "$version produced 96 address encodings"
done
for project in legacy v4 v5 v6 v7 v8 v9 osmosis gaia; do
    cmp "target/address-encoding/$project/encode.tsv" target/address-encoding/celestia/encode.tsv
done
cmp target/address-encoding/celestia/encode.tsv crates/types/tests/fixtures/encode.tsv
