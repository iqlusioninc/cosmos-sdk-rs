#!/usr/bin/env bash
# Regenerate the keeper traces with the application Go modules.
set -euo pipefail
root=$PWD
source "$root/conformance/sdk-module.sh"
out="$root/target/evidence-vectors"
mkdir -p "$out"
for project in "${sdk_projects[@]}"; do
    work="$out/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/evidence/main.go" "$root/conformance/evidence/$keeper" "$work/"
    (
        cd "$work"
        go build -p 3 -mod=readonly -o vectors main.go keeper.go
        ./vectors >evidence.tsv
        test "$(grep -c -v '^store' evidence.tsv)" -eq 21
        case "$project" in
            legacy) fixture=legacy ;;
            celestia) fixture=celestia ;;
            *) fixture=upstream ;;
        esac
        cmp evidence.tsv "$root/crates/slashing/tests/evidence/$fixture.tsv"
    )
done
