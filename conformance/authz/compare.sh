#!/usr/bin/env bash
set -euo pipefail
root="$PWD"
export GOWORK=off GOMAXPROCS=4 GOMEMLIMIT=8GiB GOEXPERIMENT=nojsonv2
for project in celestia osmosis gaia; do
    export GOTOOLCHAIN=go1.26.10
    case "$project" in
        celestia) dir="$1" ;;
        osmosis) dir="$2" ;;
        gaia) dir="$3"; export GOTOOLCHAIN=go1.26.11 ;;
    esac
    work="$root/target/authz-vectors/$project"
    mkdir -p "$work"
    cp "$dir/go.mod" "$dir/go.sum" "$work/"
    cp "$root/conformance/authz/main.go" "$work/"
    (cd "$work" && go run -p 4 -mod=readonly main.go >send.tsv)
    test "$(wc -l <"$work/send.tsv")" -eq 108
    cmp "$work/send.tsv" "$root/target/authz-vectors/celestia/send.tsv"
    cmp "$work/send.tsv" "$root/crates/coins/tests/fixtures/send-authorization.tsv"
    echo "$project matches"
done
