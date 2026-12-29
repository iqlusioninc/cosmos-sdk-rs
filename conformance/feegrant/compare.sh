#!/usr/bin/env bash
# Exercise the selected feegrant code with each Go application's module graph.
set -euo pipefail
root="$PWD"
export GOWORK=off GOMAXPROCS=3 GOMEMLIMIT=6GiB GOEXPERIMENT=nojsonv2
for project in celestia osmosis gaia; do
    export GOTOOLCHAIN=go1.26.10
    version=v0.1.1
    case "$project" in
        celestia) dir="$1" ;;
        osmosis) dir="$2" ;;
        gaia) dir="$3"; version=v0.2.0; export GOTOOLCHAIN=go1.26.11 ;;
    esac
    work="$root/target/feegrant-vectors/$project"
    mkdir -p "$work"
    install -m 0644 "$dir/go.mod" "$dir/go.sum" "$work/"
    cp "$root/conformance/feegrant/main.go" "$work/"
    (
        cd "$work"
        test "$(go list -mod=readonly -m -f '{{.Version}}' cosmossdk.io/x/feegrant)" = "$version"
        go build -p 3 -mod=readonly -o vectors main.go
        ./vectors >checks.tsv
        ./vectors accept >accept.tsv
    )
    test "$(wc -l <"$work/checks.tsv")" -eq 358
    cmp "$work/checks.tsv" "$root/target/feegrant-vectors/celestia/checks.tsv"
    test "$(wc -l <"$work/accept.tsv")" -eq 300
    cmp "$work/accept.tsv" "$root/target/feegrant-vectors/celestia/accept.tsv"
    echo "$project agrees"
done
cmp target/feegrant-vectors/celestia/checks.tsv crates/coins/tests/fixtures/feegrant.tsv
cmp target/feegrant-vectors/celestia/accept.tsv crates/coins/tests/fixtures/feegrant-accept.tsv
