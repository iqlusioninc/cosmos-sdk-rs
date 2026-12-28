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
        go run -p 3 -mod=readonly main.go keeper.go >accounts.tsv
        test "$(wc -l <accounts.tsv)" -eq 80
    )
    echo "$version produced 80 staking traces"
done
for project in "${sdk_projects[@]}"; do
    cmp "$out/$project/accounts.tsv" "$out/osmosis/accounts.tsv"
done
cmp "$out/osmosis/accounts.tsv" crates/coins/tests/fixtures/redemption.tsv
