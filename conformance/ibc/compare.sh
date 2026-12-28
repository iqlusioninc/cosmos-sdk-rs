#!/usr/bin/env bash
set -euo pipefail
# Run from the SDK workspace. Never modify an application's module files.
root="$PWD"
export GOWORK=off GOMAXPROCS=4 GOMEMLIMIT=8GiB
mkdir -p "$root/target/ibc-vectors"
for project in celestia osmosis gaia; do
    case "$project" in
        celestia) dir="$1" ;;
        osmosis) dir="$2" ;;
        gaia) dir="$3" ;;
    esac
    work="$root/target/ibc-vectors/$project"
    mkdir -p "$work"
    cp "$dir/go.mod" "$dir/go.sum" "$work/"
    cp "$root/conformance/ibc/main.go" "$work/"
    if [[ $project == gaia ]]; then
        sed -i 's|ibc-go/v8/|ibc-go/v10/|g;s/CommitPacket(nil, p)/CommitPacket(p)/' "$work/main.go"
    fi
    (cd "$work" && go run -p 4 -mod=readonly main.go >vectors.tsv)
    test "$(wc -l <"$work/vectors.tsv")" -eq 120
    cmp "$root/target/ibc-vectors/celestia/vectors.tsv" "$work/vectors.tsv"
    echo "$project matches"
done
