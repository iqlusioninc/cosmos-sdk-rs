#!/usr/bin/env bash
# Exercise the selected packet-forward code with each Go application's module graph.
set -euo pipefail
root="$PWD"
export GOWORK=off GOMAXPROCS=3 GOMEMLIMIT=6GiB GOEXPERIMENT=nojsonv2
for project in celestia osmosis gaia; do
    export GOTOOLCHAIN=go1.26.10
    module=github.com/cosmos/ibc-apps/middleware/packet-forward-middleware
    version=v8.2.0; major=v8
    case "$project" in
        celestia) dir="$1" ;;
        osmosis) dir="$2" ;;
        gaia) dir="$3"; version=v10.6.0; major=v10; export GOTOOLCHAIN=go1.26.11 ;;
    esac
    work="$root/target/forward-vectors/$project"
    mkdir -p "$work"
    install -m 0644 "$dir/go.mod" "$dir/go.sum" "$work/"
    cp "$root/conformance/forward/main.go" "$work/"
    sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/next/main.go" >"$work/next.go"
    if [[ $project == gaia ]]; then
        sed -i 's|middleware/v8/|middleware/v10/|g' "$work/main.go"
    fi
    (
        cd "$work"
        test "$(go list -mod=readonly -m -f '{{.Version}}' "$module/$major")" = "$version"
        go run -p 3 -mod=readonly main.go >checks.tsv
        go run -p 3 -mod=readonly next.go >next.tsv
    )
    test "$(wc -l <"$work/checks.tsv")" -eq 46
    cmp "$work/checks.tsv" "$root/target/forward-vectors/celestia/checks.tsv"
    cmp "$work/next.tsv" "$root/crates/ibc/tests/forward-next.tsv"
    echo "$project agrees"
done
cmp target/forward-vectors/celestia/checks.tsv crates/ibc/tests/forward.tsv
