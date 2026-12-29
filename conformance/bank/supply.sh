#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
mkdir -p target/bank
fixture="$root/target/bank/supply.tsv"
: >"$fixture"
for project in celestia osmosis gaia; do
    work="$root/target/bank/$project"
    sdk_module "$project" "$work" "$@"
    hooks=standard
    if [ "$project" = osmosis ]; then hooks=osmosis; fi
    (
        cd "$work"
        generator="$root/conformance/bank"
        SUPPLY_FIXTURE="$work/supply.tsv" go test -p 3 -count=1 -mod=readonly \
            "$generator/main.go" "$generator/$hooks.go" "$generator/supply_test.go"
    )
    test "$(wc -l <"$work/supply.tsv")" -eq 9
    awk -v mod="$version" '{print mod "\t" $0}' "$work/supply.tsv" >>"$fixture"
done
cmp "$fixture" crates/coins/tests/fixtures/supply.tsv
