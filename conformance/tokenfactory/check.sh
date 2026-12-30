#!/usr/bin/env bash
# Run the same scenarios in Gaia's dependency graph and in Osmosis v33.
# Both keepers read their module's authority store using an SDK context.
set -euo pipefail
export GOMAXPROCS=3 GOWORK=off GOMEMLIMIT=6GiB GOEXPERIMENT=nojsonv2
root="$PWD"
src="$root/conformance/tokenfactory"
work="$root/target/tokenfactory"
mkdir -p "$work"
for app in cosmos osmosis; do
    if [[ "$app" == cosmos ]]; then
        dir=$1
        export GOTOOLCHAIN=go1.26.11
        version=$(cd "$dir" && go list -mod=readonly -m -f '{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' github.com/cosmos/tokenfactory)
        test "$version" = github.com/cosmos/tokenfactory@v0.53.5
        cp "$src/main.go" "$work/main.go"
    else
        dir=$2
        export GOTOOLCHAIN=go1.26.10
        test "$(git -C "$dir" describe --exact-match --tags HEAD)" = v33.0.0
        test "$(cd "$dir" && go list -mod=readonly -m -f '{{.Path}}')" = github.com/osmosis-labs/osmosis/v33
        sed 's|github.com/cosmos/tokenfactory/|github.com/osmosis-labs/osmosis/v33/|g' "$src/main.go" >"$work/main.go"
    fi
    cp "$src/$app.go" "$work/release.go"
    (cd "$dir" && go run -mod=readonly -p 3 "$work/main.go" "$work/release.go") >"$work/$app.tsv"
    test "$(wc -l <"$work/$app.tsv")" -eq 24
    diff -u "$root/crates/types/tests/tokenfactory/$app.tsv" "$work/$app.tsv"
done
