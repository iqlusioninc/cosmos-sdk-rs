#!/usr/bin/env bash
# Exercise the selected packet-forward code with each Go application's module graph.
set -euo pipefail
root="$PWD"
export GOWORK=off GOMAXPROCS=3 GOMEMLIMIT=6GiB GOEXPERIMENT=nojsonv2
module=github.com/cosmos/ibc-apps/middleware/packet-forward-middleware

# Two float64 inputs exceed the signed integer range. Upstream Go defines
# that conversion per architecture. The Celestia fork rejects both inputs.
portable() {
    awk -F '\t' '$1 != "timeout" || ($2 != "39323233333732303336383534373735383038" && $2 != "2d31653230")' "$1"
}

for project in celestia osmosis gaia celestia12; do
    export GOTOOLCHAIN=go1.26.10
    version=v8.2.0; major=v8; effective="$module"
    profile=upstream-amd64
    case "$project" in
        celestia) dir="$1" ;;
        osmosis) dir="$2" ;;
        gaia) dir="$3"; version=v10.6.0; major=v10; export GOTOOLCHAIN=go1.26.11 ;;
        celestia12)
            dir="${4:-$1/../pfm-fork}"
            effective=github.com/celestiaorg/ibc-apps/middleware/packet-forward-middleware
            version=v8.2.1-celestia
            profile=celestia
            ;;
    esac
    work="$root/target/forward-vectors/$project"
    mkdir -p "$work"
    install -m 0644 "$dir/go.mod" "$dir/go.sum" "$work/"
    (
        cd "$work"
        identity='{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}'
        test "$(go list -mod=readonly -m -f "$identity" "$module/$major")" = "$effective/$major@$version"
        sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/rules/main.go" >rules.go
        sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/metadata/main.go" >metadata.go
        go run -p 3 -mod=readonly metadata.go >metadata.tsv
        test "$(wc -l <metadata.tsv)" -eq 43
        cmp metadata.tsv "$root/crates/ibc/tests/metadata-${profile%-amd64}.tsv"
        sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/validate/main.go" >validate.go
        go run -p 3 -mod=readonly validate.go >validate.tsv
        test "$(wc -l <validate.tsv)" -eq 26
        cmp validate.tsv "$root/crates/ibc/tests/validate-$project.tsv"
        go run -p 3 -mod=readonly rules.go >rules.tsv
        test "$(wc -l <rules.tsv)" -eq 54
        reference="$root/crates/ibc/tests/memo-$profile.tsv"
        if [[ $project == celestia12 || $(go env GOARCH) == amd64 ]]; then
            cmp rules.tsv "$reference"
        else
            cmp <(portable rules.tsv) <(portable "$reference")
        fi
        if [[ $project != celestia12 ]]; then
            sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/main.go" >main.go
            sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/next/main.go" >next.go
            go run -p 3 -mod=readonly main.go >checks.tsv
            go run -p 3 -mod=readonly next.go >next.tsv
            test "$(wc -l <checks.tsv)" -eq 46
            cmp checks.tsv "$root/crates/ibc/tests/forward.tsv"
            cmp next.tsv "$root/crates/ibc/tests/forward-next.tsv"
        fi
    )
    echo "$project agrees"
done
