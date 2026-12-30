#!/usr/bin/env bash
# Compare the native bank keeper methods and their SDK gas consumption.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
mkdir -p target/bank
fixture="$root/target/bank/reads.tsv"
: > "$fixture"
for project in celestia osmosis gaia; do
    work="$root/target/bank/$project"
    sdk_module "$project" "$work" "$@"
    hooks=standard
    if [ "$project" = osmosis ]; then hooks=osmosis; fi
    (
        cd "$work"
        generator="$root/conformance/bank"
        READ_FIXTURE="$work/reads.tsv" go test -p 3 -count=1 -mod=readonly \
            "$generator/main.go" "$generator/$hooks.go" "$generator/reads_test.go"
    )
    test "$(wc -l <"$work/reads.tsv")" -eq 8
    awk -v mod="$version" '{print mod "\t" $0}' "$work/reads.tsv" >>"$fixture"
done
cmp "$fixture" crates/coins/tests/fixtures/reads.tsv
