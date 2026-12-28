#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
out="$root/target/staking-vectors"
for project in "${sdk_projects[@]}"; do
    work="$out/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/staking/main.go" "$work/"
    cp "$root/conformance/staking/$keeper" "$work/"
    (
        cd "$work"
        go build -p 3 -mod=readonly -o vectors main.go keeper.go
        ./vectors >accounts.tsv
        ./vectors unbond >unbond.tsv
        test "$(wc -l <unbond.tsv)" -eq 8
        test "$(wc -l <accounts.tsv)" -eq 80
    )
    echo "$version produced 80 redemptions and 8 unbonding traces"
done
for project in "${sdk_projects[@]}"; do
    if [[ $project != legacy ]]; then
        cmp "$out/$project/unbond.tsv" "$out/osmosis/unbond.tsv"
    fi
    cmp "$out/$project/accounts.tsv" "$out/osmosis/accounts.tsv"
done
cmp "$out/osmosis/accounts.tsv" crates/coins/tests/fixtures/redemption.tsv
cmp "$out/osmosis/unbond.tsv" crates/store/tests/fixtures/unbonding.tsv
cmp "$out/legacy/unbond.tsv" crates/store/tests/fixtures/unbonding-legacy.tsv
