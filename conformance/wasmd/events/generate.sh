#!/usr/bin/env bash
# Run from the Rust workspace with the Osmosis and Gaia Go checkouts.
set -euo pipefail
root="$PWD"
export GOWORK=off
module=github.com/CosmWasm/wasmd
for chain in osmosis gaia; do
    if [[ $chain == osmosis ]]; then
        dir="$1"; version=v0.54.12; export GOTOOLCHAIN=go1.26.10
    else
        dir="$2"; version=v0.60.11; export GOTOOLCHAIN=go1.26.11
    fi
    work="$root/target/wasmd-events/$chain"
    mkdir -p "$work"
    (
        cd "$dir"
        test "$(go list -mod=readonly -m -f '{{.Version}}' "$module")" = "$version"
        keeper="$(go list -mod=readonly -m -f '{{.Dir}}' "$module")/x/wasm/keeper"
        install -m 0644 "$keeper/events.go" "$work/events.go"
        cp "$root/conformance/wasmd/events/events_test.go" "$work/events_test.go"
        export COSMOS_WASMD_OUT="$work/events.tsv"
        go test -mod=readonly -count=1 -p 2 "$work/events.go" "$work/events_test.go"
    )
    test "$(wc -l < "$work/events.tsv")" -eq 152
done
cmp target/wasmd-events/osmosis/events.tsv target/wasmd-events/gaia/events.tsv
cmp target/wasmd-events/osmosis/events.tsv crates/wasmd/tests/fixtures/events.tsv
test "$(wc -l < target/wasmd-events/osmosis/events.tsv.responses)" -eq 24
cmp target/wasmd-events/osmosis/events.tsv.responses target/wasmd-events/gaia/events.tsv.responses
cmp target/wasmd-events/osmosis/events.tsv.responses crates/wasmd/tests/fixtures/responses.tsv
