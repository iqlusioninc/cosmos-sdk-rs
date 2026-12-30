#!/usr/bin/env bash
# Supply the Celestia oracles, Osmosis, Gaia and Celestia v12 app trees.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}" v12; do
    work="$root/target/governance-vectors/$project"
    if [[ $project == v12 ]]; then
        export GOTOOLCHAIN=go1.26.12
        mkdir -p "$work"
        install -m 0644 "$4/go.mod" "$4/go.sum" "$work/"
        keeper=keeper.go
        version=github.com/celestiaorg/cosmos-sdk@v0.53.11
    else
        sdk_module "$project" "$work" "$@"
    fi
    source_dir="$root/conformance/governance"
    cp "$source_dir/main.go" "$source_dir/tally.go" "$source_dir/$keeper" "$source_dir/${keeper%keeper.go}power.go" \
        "$source_dir/${keeper%keeper.go}cancel.go" "$source_dir/deadline_cases.go" "$source_dir/${keeper%keeper.go}deadline.go" \
        "$source_dir/limits.go" "$source_dir/metadata.go" "$source_dir/deposit_cases.go" "$source_dir/${keeper%keeper.go}deposit.go" "$work/"
    (
        cd "$work"
        test "$(go list -mod=readonly -m -f '{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' github.com/cosmos/cosmos-sdk)" = "$version"
        go build -p 3 -mod=readonly -o vectors main.go keeper.go tally.go power.go deposit.go deposit_cases.go metadata.go limits.go deadline_cases.go deadline.go cancel.go
        ./vectors >votes.tsv
        ./vectors tally >tallies.tsv
        ./vectors deadlines >deadlines.tsv
        ./vectors cancel >cancel.tsv
        ./vectors deposits >deposits.tsv
        ./vectors keys >keys.tsv
        ./vectors metadata >metadata.tsv
        ./vectors limits >limits.tsv
    )
    test "$(wc -l <"$work/votes.tsv")" -eq 46
    cmp "$work/votes.tsv" "$root/crates/coins/tests/fixtures/governance.tsv"
    case "$project" in
        legacy|gaia) fixture=tally-$project.tsv ;;
        *) fixture=tally.tsv ;;
    esac
    cmp "$work/tallies.tsv" "$root/crates/coins/tests/fixtures/$fixture"
    if [[ $project == legacy ]]; then
        test ! -s "$work/cancel.tsv"
    else
        cmp "$work/cancel.tsv" "$root/crates/coins/tests/fixtures/cancel.tsv"
    fi
    fixture=deadlines.tsv
    if [[ $project == legacy ]]; then fixture=deadlines-legacy.tsv; fi
    cmp "$work/deadlines.tsv" "$root/crates/coins/tests/fixtures/$fixture"
    fixture=deposits.tsv
    if [[ $project == legacy ]]; then fixture=deposits-legacy.tsv; fi
    cmp "$work/deposits.tsv" "$root/crates/coins/tests/fixtures/$fixture"
    fixture=governance.tsv
    if [[ $project == legacy ]]; then fixture=governance-legacy.tsv; fi
    cmp "$work/keys.tsv" "$root/crates/store/tests/fixtures/$fixture"
    fixture=metadata.tsv
    if [[ $project == legacy ]]; then fixture=metadata-legacy.tsv; fi
    cmp "$work/metadata.tsv" "$root/crates/json/tests/fixtures/$fixture"
    fixture=governance.tsv
    if [[ $project == legacy ]]; then fixture=governance-legacy.tsv; fi
    cmp "$work/limits.tsv" "$root/crates/types/tests/fixtures/$fixture"
    echo "$project agrees"
done
