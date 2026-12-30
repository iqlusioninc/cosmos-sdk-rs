#!/usr/bin/env bash
# Run in the SDK checkout with the Celestia oracles, Osmosis v33.0.0 and
# Gaia v29.2.1 Go checkouts as arguments. No application is started.
set -euo pipefail
root="$PWD"
src="$root/conformance/address/modules"
out="$root/target/module-recipients"
mkdir -p "$out"
export GOWORK=off GOEXPERIMENT=nojsonv2 GOMAXPROCS=4
for project in osmosis gaia celestia; do
    (
        export GOTOOLCHAIN=go1.26.10
        case "$project" in
            osmosis) cd "$2" ;;
            gaia) cd "$3"; export GOTOOLCHAIN=go1.26.11 ;;
            celestia) cd "$1/v11-oracle" ;;
        esac
        go run -mod=readonly -p 4 "$src/main.go" "$src/$project.go" >"$out/$project.tsv"
    )
    cmp "$out/$project.tsv" "$root/crates/types/tests/fixtures/modules-$project.tsv"
    echo "$project module recipients match"
done
