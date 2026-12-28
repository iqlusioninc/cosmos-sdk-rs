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
        go build -p 3 -mod=readonly -o "$root/target/wasmd-staking/querier" "$src/main.go"
        for prefix in cosmos osmo; do
            "$root/target/wasmd-staking/querier" "$prefix" < "$src/cases.tsv"
        done > "$root/target/wasmd-staking/$chain.tsv"
        for prefix in cosmos osmo; do
            "$root/target/wasmd-staking/querier" "$prefix" < "$src/single.tsv"
        done > "$root/target/wasmd-staking/$chain-single.tsv"
    )
    test "$(wc -l < "target/wasmd-staking/$chain-single.tsv")" -eq 12
    test "$(wc -l < "target/wasmd-staking/$chain.tsv")" -eq 10
done
cmp target/wasmd-staking/{osmosis,gaia}.tsv
cmp target/wasmd-staking/osmosis.tsv crates/wasmd/tests/fixtures/delegations.tsv
cmp target/wasmd-staking/{osmosis,gaia}-single.tsv
cmp target/wasmd-staking/osmosis-single.tsv crates/wasmd/tests/fixtures/single.tsv
