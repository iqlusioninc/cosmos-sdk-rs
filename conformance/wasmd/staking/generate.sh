#!/usr/bin/env bash
# Pass the two Go application checkouts. Neither is modified.
set -euo pipefail
root=$PWD
src="$root/conformance/wasmd/staking"
export GOWORK=off GOEXPERIMENT=nojsonv2 GOMAXPROCS=3 GOMEMLIMIT=6GiB
mkdir -p target/wasmd-staking
for chain in osmosis gaia; do
    if [[ $chain == osmosis ]]; then
        dir=$1; version=v0.54.12; export GOTOOLCHAIN=go1.26.10
    else
        dir=$2; version=v0.60.11; export GOTOOLCHAIN=go1.26.11
    fi
    (
        cd "$dir"
        test "$(go list -mod=readonly -m -f '{{.Version}}' github.com/CosmWasm/wasmd)" = "$version"
        for prefix in cosmos osmo; do
            go run -p 3 -mod=readonly "$src/main.go" "$prefix" < "$src/cases.tsv"
        done
    ) > "target/wasmd-staking/$chain.tsv"
    test "$(wc -l < "target/wasmd-staking/$chain.tsv")" -eq 10
done
cmp target/wasmd-staking/{osmosis,gaia}.tsv
cmp target/wasmd-staking/osmosis.tsv crates/wasmd/tests/fixtures/delegations.tsv
