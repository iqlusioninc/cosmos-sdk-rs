#!/usr/bin/env bash
# Compare the keeper's supply writes and Coin.Sub panic text.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
generator="$root/conformance/bank"
for project in "${sdk_projects[@]}"; do
    work="$root/target/bank/$project"
    sdk_module "$project" "$work" "$@"
    (
        cd "$work"
        if [[ $project == legacy ]]; then
            files=("$generator/module_legacy.go")
        else
            hooks=standard
            if [[ $project == osmosis ]]; then hooks=osmosis; fi
            files=("$generator/main.go" "$generator/$hooks.go" "$generator/module.go")
        fi
        MODULE_SUPPLY_FIXTURE="$work/module.tsv" go test -p 3 -count=1 -mod=readonly \
            "${files[@]}" "$generator/module_test.go"
        test "$(wc -l <module.tsv)" -eq 8
        echo "$version produced 8 bank supply changes"
    )
done
for project in "${sdk_projects[@]}"; do
    if [[ $project != legacy ]]; then
        cmp "target/bank/$project/module.tsv" target/bank/osmosis/module.tsv
    fi
done
cmp target/bank/osmosis/module.tsv crates/coins/tests/fixtures/module.tsv
cmp target/bank/legacy/module.tsv crates/coins/tests/fixtures/module-legacy.tsv
