#!/usr/bin/env bash
# Compare the keeper's supply writes and Coin.Sub panic text.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
generator="$root/conformance/bank"
if [[ $# -ge 4 ]]; then
    sdk_projects+=(v12)
fi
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
        SEND_FIXTURE="$work/send.tsv" go test -p 3 -count=1 -mod=readonly \
            "${files[@]}" "$generator/send_test.go"
        test "$(wc -l <send.tsv)" -eq 28
        echo "$version produced 8 bank supply changes and 28 send checks"
    )
done
for project in "${sdk_projects[@]}"; do
    if [[ $project != legacy ]]; then
        cmp "target/bank/$project/module.tsv" target/bank/osmosis/module.tsv
        cmp "target/bank/$project/send.tsv" target/bank/osmosis/send.tsv
    fi
done
cmp target/bank/osmosis/module.tsv crates/coins/tests/fixtures/module.tsv
cmp target/bank/legacy/module.tsv crates/coins/tests/fixtures/module-legacy.tsv
cmp target/bank/osmosis/send.tsv crates/coins/tests/fixtures/send.tsv
cmp target/bank/legacy/send.tsv crates/coins/tests/fixtures/send-legacy.tsv
