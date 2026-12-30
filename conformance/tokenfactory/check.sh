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
        cp "$src/main.go" "$src/create.go" "$src/authority.go" "$work/"
    else
        dir=$2
        export GOTOOLCHAIN=go1.26.10
        test "$(git -C "$dir" describe --exact-match --tags HEAD)" = v33.0.0
        test "$(cd "$dir" && go list -mod=readonly -m -f '{{.Path}}')" = github.com/osmosis-labs/osmosis/v33
        for source in main.go create.go authority.go; do
            sed 's|github.com/cosmos/tokenfactory/|github.com/osmosis-labs/osmosis/v33/|g' "$src/$source" >"$work/$source"
        done
    fi
    cp "$src/$app.go" "$work/release.go"
    (cd "$dir" && go build -mod=readonly -p 3 -o "$work/$app" "$work/main.go" "$work/create.go" "$work/authority.go" "$work/release.go")
    "$work/$app" >"$work/$app.tsv"
    "$work/$app" create >"$work/$app-create.tsv"
    "$work/$app" authority >"$work/$app-authority.tsv"
    test "$(wc -l <"$work/$app-authority.tsv")" -eq 15
    test "$(wc -l <"$work/$app.tsv")" -eq 24
    diff -u "$root/crates/types/tests/tokenfactory/$app.tsv" "$work/$app.tsv"
    test "$(wc -l <"$work/$app-create.tsv")" -eq 13
    diff -u "$root/crates/types/tests/tokenfactory/$app-create.tsv" "$work/$app-create.tsv"
    diff -u "$root/crates/types/tests/tokenfactory/$app-authority.tsv" "$work/$app-authority.tsv"
done
