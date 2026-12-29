#!/usr/bin/env bash
# Compare both standalone releases and the legacy in-tree feegrant module.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}"; do
    work="$root/target/feegrant-vectors/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/feegrant/main.go" "$work/"
    (
        cd "$work"
        if [[ $project == legacy ]]; then
            sed -i 's|cosmossdk.io/store/types|github.com/cosmos/cosmos-sdk/store/types|;s|cosmossdk.io/x/feegrant|github.com/cosmos/cosmos-sdk/x/feegrant|' main.go
        else
            grant=v0.1.1
            if [[ $project == gaia ]]; then grant=v0.2.0; fi
            test "$(go list -mod=readonly -m -f '{{if .Replace}}{{.Replace.Path}}@{{.Replace.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' cosmossdk.io/x/feegrant)" = "cosmossdk.io/x/feegrant@$grant"
        fi
        go build -p 3 -mod=readonly -o vectors main.go
        ./vectors >checks.tsv
        ./vectors accept >accept.tsv
    )
    test "$(wc -l <"$work/checks.tsv")" -eq 358
    cmp "$work/checks.tsv" "$root/crates/coins/tests/fixtures/feegrant.tsv"
    test "$(wc -l <"$work/accept.tsv")" -eq 300
    cmp "$work/accept.tsv" "$root/crates/coins/tests/fixtures/feegrant-accept.tsv"
    echo "$project agrees"
done
