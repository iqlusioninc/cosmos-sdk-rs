#!/usr/bin/env bash
# Compare supply writes, send policy, Coin.Sub and raw coin validation.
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
        STAKE_FIXTURE="$work/stake.tsv" go test -p 3 -count=1 -mod=readonly \
            "${files[@]}" "$generator/stake_test.go"
        suffix=""
        if [[ $project == osmosis ]]; then suffix="-osmosis"; fi
        cmp stake.tsv "$root/crates/coins/tests/fixtures/stake$suffix.tsv"
        go run -p 3 -mod=readonly "$generator/add/main.go" >add.tsv
        cmp add.tsv "$root/crates/coins/tests/fixtures/add.tsv"
        go run -p 3 -mod=readonly "$generator/add/main.go" compare >compare.tsv
        cmp compare.tsv "$root/crates/coins/tests/fixtures/compare.tsv"
        go run -p 3 -mod=readonly "$generator/add/main.go" subtract >subtract.tsv
        cmp subtract.tsv "$root/crates/coins/tests/fixtures/subtract.tsv"
        go run -p 3 -mod=readonly "$generator/find/main.go" >find.tsv
        cmp find.tsv "$root/crates/types/tests/fixtures/find.tsv"
        go run -p 3 -mod=readonly "$generator/validate/main.go" >validation.tsv
        case "$project" in
            osmosis|legacy) suffix="-$project" ;;
            *) suffix="" ;;
        esac
        cmp validation.tsv "$root/crates/types/tests/fixtures/coins$suffix.tsv"
        go run -p 3 -mod=readonly "$generator/add/main.go" new >new.tsv
        suffix=""
        if [[ $project == osmosis ]]; then suffix="-osmosis"; fi
        cmp new.tsv "$root/crates/coins/tests/fixtures/new$suffix.tsv"
        mode=current
        suffix=""
        if [[ $project == legacy ]]; then
            mode=legacy
            suffix="-legacy"
        fi
        go run -p 3 -mod=readonly "$generator/multi/main.go" "$generator/multi/$mode.go" >multi.tsv
        cmp multi.tsv "$root/crates/coins/tests/fixtures/multi$suffix.tsv"
        echo "$version produced 8 supply changes, 28 send checks, 16 stake transfers, 31 coin checks, 32 constructors with raw payments, 24 additions, 16 subtractions, 256 coin comparisons, 190 integer lookups, 171 decimal lookups and 20 multi-send checks"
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
