#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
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
            files=("$generator/debit_legacy.go")
        else
            hooks=standard
            if [[ $project == osmosis ]]; then hooks=osmosis; fi
            files=("$generator/main.go" "$generator/$hooks.go" "$generator/debit.go")
        fi
        DEBIT_FIXTURE="$work/debit.tsv" go test -p 3 -count=1 -mod=readonly \
            "${files[@]}" "$generator/debit_test.go"
        test "$(wc -l <debit.tsv)" -eq 10
        echo "$version produced 10 bank debits"
    )
done
for project in "${sdk_projects[@]}"; do
    if [[ $project != legacy ]]; then
        cmp "target/bank/$project/debit.tsv" target/bank/osmosis/debit.tsv
    fi
done
cmp target/bank/osmosis/debit.tsv crates/coins/tests/fixtures/debit.tsv
cmp target/bank/legacy/debit.tsv crates/coins/tests/fixtures/debit-legacy.tsv
