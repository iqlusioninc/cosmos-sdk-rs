#!/usr/bin/env bash
# Run the two pinned keepers with the dependencies of the consuming applications.
set -euo pipefail
root="$PWD"
export GOWORK=off GOEXPERIMENT=nojsonv2 GOMAXPROCS=3 GOMEMLIMIT=6GiB
module=github.com/CosmWasm/wasmd
for chain in osmosis gaia; do
    if [[ $chain == osmosis ]]; then
        dir="$1"; version=v0.54.12; export GOTOOLCHAIN=go1.26.10
    else
        dir="$2"; version=v0.60.11; export GOTOOLCHAIN=go1.26.11
    fi
    work="$root/target/wasmd-replies/$chain"
    mkdir -p "$work"
    (
        cd "$dir"
        test "$(go list -mod=readonly -m -f '{{.Version}}' "$module")" = "$version"
        # The replyer interface has a package-private method. Compile the
        # reference test alongside just the keeper's selected Go sources.
        pkg="$module/x/wasm/keeper"
        keeper=$(go list -mod=readonly -f '{{.Dir}}' "$pkg")
        go list -mod=readonly -f '{{range .GoFiles}}{{println .}}{{end}}' "$pkg" >"$work/files"
        files=()
        while read -r file; do
            [[ -n $file ]] || continue
            install -m 0644 "$keeper/$file" "$work/$file"
            files+=("$work/$file")
        done <"$work/files"
        cp "$root/conformance/wasmd/replies/replies_test.go" "$work/replies_test.go"
        cp "$root/conformance/wasmd/replies/coins_test.go" "$work/coins_test.go"
        cp "$root/conformance/wasmd/replies/runtime_test.go" "$work/runtime_test.go"
        cp "$root/conformance/wasmd/replies/scan_test.go" "$work/scan_test.go"
        cp "$root/conformance/wasmd/replies/subgas_test.go" "$work/subgas_test.go"
        export COSMOS_WASMD_OUT="$work/replies.tsv"
        go test -mod=readonly -count=1 -p 2 "${files[@]}" "$work/replies_test.go" "$work/coins_test.go" "$work/runtime_test.go" "$work/scan_test.go" "$work/subgas_test.go"
    )
    test "$(wc -l < "$work/replies.tsv.gas")" -eq 52
    test "$(wc -l < "$work/replies.tsv.recover")" -eq 9
    test "$(wc -l < "$work/replies.tsv.scan")" -eq 32
    test "$(wc -l < "$work/replies.tsv.result")" -eq 14
    test "$(wc -l < "$work/replies.tsv.query")" -eq 13
    test "$(wc -l < "$work/replies.tsv.runtime")" -eq 21
    cmp "$work/replies.tsv.runtime" "crates/wasmd/tests/fixtures/runtime-$version.tsv"
    test "$(wc -l < "$work/replies.tsv.coins")" -eq 10
    test "$(wc -l < "$work/replies.tsv")" -eq 20
    test "$(wc -l < "$work/replies.tsv.events")" -eq 4
done
cmp target/wasmd-replies/osmosis/replies.tsv target/wasmd-replies/gaia/replies.tsv
cmp target/wasmd-replies/osmosis/replies.tsv crates/wasmd/tests/fixtures/replies.tsv
cmp target/wasmd-replies/osmosis/replies.tsv.events target/wasmd-replies/gaia/replies.tsv.events
cmp target/wasmd-replies/osmosis/replies.tsv.events crates/wasmd/tests/fixtures/child_events.tsv
cmp target/wasmd-replies/osmosis/replies.tsv.coins target/wasmd-replies/gaia/replies.tsv.coins
cmp target/wasmd-replies/osmosis/replies.tsv.coins crates/coins/tests/fixtures/wasm-coins.tsv
cmp target/wasmd-replies/osmosis/replies.tsv.query target/wasmd-replies/gaia/replies.tsv.query
cmp target/wasmd-replies/osmosis/replies.tsv.query crates/wasmd/tests/fixtures/query.tsv
cmp target/wasmd-replies/osmosis/replies.tsv.result target/wasmd-replies/gaia/replies.tsv.result
cmp target/wasmd-replies/osmosis/replies.tsv.result crates/wasmd/tests/fixtures/response.tsv
cmp target/wasmd-replies/osmosis/replies.tsv.scan target/wasmd-replies/gaia/replies.tsv.scan
cmp target/wasmd-replies/osmosis/replies.tsv.scan crates/wasmd/tests/fixtures/scan.tsv
cmp target/wasmd-replies/osmosis/replies.tsv.gas target/wasmd-replies/gaia/replies.tsv.gas
cmp target/wasmd-replies/osmosis/replies.tsv.gas crates/wasmd/tests/fixtures/submessage-gas.tsv
cmp target/wasmd-replies/osmosis/replies.tsv.recover target/wasmd-replies/gaia/replies.tsv.recover
cmp target/wasmd-replies/osmosis/replies.tsv.recover crates/wasmd/tests/fixtures/submessage-recovered.tsv
