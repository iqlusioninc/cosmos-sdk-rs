#!/usr/bin/env bash
# Arguments are the Celestia conformance directory and Osmosis and Gaia Go roots.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
out="$root/target/gas-vectors"
for project in "${sdk_projects[@]}"; do
    work="$out/$project"
    sdk_module "$project" "$work" "$@"
    # The store lived under the SDK module until the 0.50 series.
    if [[ $project == legacy ]]; then
        sed 's|cosmossdk.io/store/|github.com/cosmos/cosmos-sdk/store/|g' \
            conformance/gas/store/main.go > "$work/store.go"
    else
        cp conformance/gas/store/main.go "$work/store.go"
    fi
    (
        cd "$work"
        go run -p 3 -mod=readonly store.go > store.tsv
        test "$(wc -l <store.tsv)" -eq 18
    )
    cmp "$work/store.tsv" "$out/celestia/store.tsv"
    echo "$version produced 18 matching KV gas traces"
done
cmp "$out/osmosis/store.tsv" crates/gas/tests/fixtures/store.tsv
