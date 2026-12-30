#!/usr/bin/env bash
# Supply the Celestia oracles, Osmosis, Gaia and Celestia v12 app trees.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}" v12; do
    work="$root/target/governance-vectors/$project"
    if [[ $project == v12 ]]; then
        export GOTOOLCHAIN=go1.26.12
        mkdir -p "$work"
        install -m 0644 "$4/go.mod" "$4/go.sum" "$work/"
        keeper=keeper.go
        version=github.com/celestiaorg/cosmos-sdk@v0.53.11
    else
        sdk_module "$project" "$work" "$@"
    fi
    cp "$root/conformance/governance/main.go" "$root/conformance/governance/$keeper" "$work/"
    (
        cd "$work"
        test "$(go list -mod=readonly -m -f '{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' github.com/cosmos/cosmos-sdk)" = "$version"
        go build -p 3 -mod=readonly -o vectors main.go keeper.go
        ./vectors >votes.tsv
    )
    test "$(wc -l <"$work/votes.tsv")" -eq 46
    cmp "$work/votes.tsv" "$root/crates/coins/tests/fixtures/governance.tsv"
    echo "$project agrees"
done
