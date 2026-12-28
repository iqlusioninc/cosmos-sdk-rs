#!/usr/bin/env bash
# Run from the SDK root with the two applications' pinned Go modules.
set -euo pipefail
root=$PWD
work="$root/target/wasmd-errors"
mkdir -p "$work"
export GOWORK=off GOEXPERIMENT=nojsonv2 GOMAXPROCS=3 GOMEMLIMIT=6GiB
for chain in osmosis gaia; do
    if [[ $chain == osmosis ]]; then
        dir=$1; version=v0.54.12; export GOTOOLCHAIN=go1.26.10
    else
        dir=$2; version=v0.60.11; export GOTOOLCHAIN=go1.26.11
    fi
    (
        cd "$dir"
        test "$(go list -mod=readonly -m -f '{{.Version}}' github.com/CosmWasm/wasmd)" = "$version"
        go run -p 3 -mod=readonly "$root/conformance/wasmd/errors/main.go" > "$work/$chain.tsv"
    )
    test "$(wc -l < "$work/$chain.tsv")" -eq 52
done
cmp "$work"/{osmosis,gaia}.tsv
cmp "$work/osmosis.tsv" crates/wasmd/tests/fixtures/errors.tsv
