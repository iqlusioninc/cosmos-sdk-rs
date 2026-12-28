#!/usr/bin/env bash
# Supply the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
out="$root/target/authz-prune"
for project in "${sdk_projects[@]}"; do
    work="$out/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/authz/prune/main.go" "$root/conformance/authz/prune/$keeper" "$work/"
    (cd "$work" && go run -p 3 -mod=readonly main.go keeper.go >deletions.tsv)
    test "$(wc -l <"$work/deletions.tsv")" -eq 9
    case $project in
        legacy|osmosis|gaia) fixture=all ;;
        *) fixture=capped ;;
    esac
    cmp "$root/crates/store/tests/fixtures/authz-$fixture.tsv" "$work/deletions.tsv"
    echo "$version matches"
done
