#!/usr/bin/env bash
# Compare x/bank Metadata.Validate across all selected SDKs.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}" v12; do
    work="$root/target/bank/$project"
    sdk_module "$project" "$work" "$@"
    (
        cd "$work"
        go run -p 3 -mod=readonly "$root/conformance/bank/metadata/main.go" >metadata.tsv
    )
    test "$(wc -l <"$work/metadata.tsv")" -eq 32
    table=metadata
    if [[ "$project" == osmosis ]]; then table=metadata-osmosis; fi
    diff -u "$root/crates/types/tests/fixtures/$table.tsv" "$work/metadata.tsv"
done
