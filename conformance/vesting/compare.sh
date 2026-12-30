#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
out="$root/target/vesting-vectors"
if [[ $# -ge 4 ]]; then
    sdk_projects+=(v12)
fi
for project in "${sdk_projects[@]}"; do
    work="$out/$project"
    sdk_module "$project" "$work" "$@"
    src="$root/conformance/vesting"
    cp "$src/main.go" "$work/"
    cp "$src/create/main.go" "$work/create.go"
    cp "$src/create/periodic.go" "$work/periodic.go"
    cp "$src/create/$keeper" "$work/create_keeper.go"
    (
        cd "$work"
        go build -p 3 -mod=readonly -o vectors main.go
        ./vectors >accounts.tsv
        ./vectors refunds >refunds.tsv
        ./vectors delegations >delegations.tsv
        cmp delegations.tsv "$root/crates/coins/tests/fixtures/vesting-delegations.tsv"
        ./vectors balances >balances.tsv
        cmp balances.tsv "$root/crates/coins/tests/fixtures/vesting-balances.tsv"
        test "$(wc -l <balances.tsv)" -eq 60
        go run -p 3 -mod=readonly create.go create_keeper.go >grants.tsv
        go build -p 3 -mod=readonly -o create_checks periodic.go create_keeper.go
        ./create_checks >periodic.tsv
        ./create_checks checks >checks.tsv
        test "$(wc -l <checks.tsv)" -eq 24
        test "$(wc -l <periodic.tsv)" -eq 38
        test "$(wc -l <grants.tsv)" -eq 30
        test "$(wc -l <refunds.tsv)" -eq 5
        test "$(wc -l <accounts.tsv)" -eq 432
    )
    case "$project" in
        legacy) group=legacy ;;
        osmosis|gaia) group=block ;;
        *) group=celestia ;;
    esac
    cmp "$work/checks.tsv" "crates/coins/tests/fixtures/vesting-checks-${group/block/modern}.tsv"
    cmp "$work/periodic.tsv" "crates/coins/tests/fixtures/vesting-periodic-${group/block/modern}.tsv"
    cmp "$work/grants.tsv" "crates/coins/tests/fixtures/vesting-grant-$group.tsv"
    echo "$version produced 30 creations, 38 periodic cases, 24 keeper calls, 432 vesting traces, 60 balance sets, 48 delegations and 5 ordered refunds"
done
if [[ $# -ge 4 ]]; then
    cmp "$out/v12/accounts.tsv" "$out/celestia/accounts.tsv"
fi
for project in v4 v5 v6 v7 v8 v9; do
    cmp "$out/$project/accounts.tsv" "$out/celestia/accounts.tsv"
done
for project in legacy gaia; do
    cmp "$out/$project/accounts.tsv" "$out/osmosis/accounts.tsv"
done
# Only the reward update, the last column, may differ.
cmp <(cut -f1-14 "$out/celestia/accounts.tsv") <(cut -f1-14 "$out/osmosis/accounts.tsv")
paste "$out/osmosis/accounts.tsv" <(cut -f15 "$out/celestia/accounts.tsv") >"$out/accounts.tsv"
cmp "$out/accounts.tsv" crates/coins/tests/fixtures/vesting.tsv

for project in "${sdk_projects[@]}"; do
    cmp "$out/$project/refunds.tsv" "$out/osmosis/refunds.tsv"
done
cmp "$out/osmosis/refunds.tsv" crates/coins/tests/fixtures/refunds.tsv
