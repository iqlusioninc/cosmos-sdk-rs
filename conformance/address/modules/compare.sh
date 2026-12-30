#!/usr/bin/env bash
# Run in the SDK checkout with the Celestia oracles, Osmosis v33.0.0 and
# Gaia v29.2.1 Go checkouts as arguments. No application is started.
set -euo pipefail
root="$PWD"
src="$root/conformance/address/modules"
out="$root/target/module-recipients"
mkdir -p "$out"
export GOWORK=off GOEXPERIMENT=nojsonv2 GOMAXPROCS=4
# The v1 oracle uses celestia-app v3.13.0 for application versions 1 to 3.
# The v4, v5 and v6 applications produce the same bank address table.
cp "$src/main.go" "$out/main.go"
for version in 1 4 5 6; do
    major=$version
    policy=BlockedAddresses
    fixture=v4-v6
    if [[ $version == 1 ]]; then
        major=3
        policy=ModuleAccountAddrs
        fixture=v1
    fi
    sed -e "s|celestia-app/v4/app|celestia-app/v$major/app|" \
        -e "s/node.BlockedAddresses()/node.$policy()/" \
        "$src/historical.go" >"$out/historical.go"
    (
        export GOTOOLCHAIN=go1.26.10
        cd "$1/v$version-oracle"
        go run -mod=readonly -p 4 "$out/main.go" "$out/historical.go" >"$out/early-$version.tsv"
    )
    cmp "$out/early-$version.tsv" "$root/crates/types/tests/fixtures/modules-$fixture.tsv"
    echo "Celestia v$version module recipients match"
done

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
