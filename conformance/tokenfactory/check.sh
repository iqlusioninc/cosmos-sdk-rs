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
        cp "$src/main.go" "$src/create.go" "$src/authority.go" "$src/force.go" "$work/"
    else
        dir=$2
        export GOTOOLCHAIN=go1.26.10
        test "$(git -C "$dir" describe --exact-match --tags HEAD)" = v33.0.0
        test "$(cd "$dir" && go list -mod=readonly -m -f '{{.Path}}')" = github.com/osmosis-labs/osmosis/v33
        for source in main.go create.go authority.go force.go; do
            sed 's|github.com/cosmos/tokenfactory/|github.com/osmosis-labs/osmosis/v33/|g' "$src/$source" >"$work/$source"
        done
    fi
    # The contract plugins decode different Go types from the same inputs.
    (cd "$dir" && go run -mod=readonly -p 3 "$src/bindings/main.go" "$src/bindings/$app.go") >"$work/$app-bindings.tsv"
    test "$(wc -l <"$work/$app-bindings.tsv")" -eq 47
    diff -u "$root/crates/wasmd/tests/fixtures/tokenfactory/$app.tsv" "$work/$app-bindings.tsv"
    (cd "$dir" && go run -mod=readonly -p 3 "$src/bindings/main.go" "$src/bindings/$app.go" -queries) >"$work/$app-queries.tsv"
    test "$(wc -l <"$work/$app-queries.tsv")" -eq 45
    diff -u "$root/crates/wasmd/tests/fixtures/tokenfactory/$app-queries.tsv" "$work/$app-queries.tsv"
    cp "$src/$app.go" "$work/release.go"
    (cd "$dir" && go build -mod=readonly -p 3 -o "$work/$app" "$work/main.go" "$work/create.go" "$work/authority.go" "$work/force.go" "$work/release.go")
    "$work/$app" >"$work/$app.tsv"
    "$work/$app" create >"$work/$app-create.tsv"
    "$work/$app" authority >"$work/$app-authority.tsv"
    "$work/$app" force >"$work/$app-force.tsv"
    "$work/$app" force-validate >"$work/$app-validate.tsv"
    profiles=1
    if [[ "$app" == cosmos ]]; then profiles=2; fi
    test "$(wc -l <"$work/$app-force.tsv")" -eq "$((1 + profiles * 11))"
    test "$(wc -l <"$work/$app-validate.tsv")" -eq "$((1 + profiles * 4))"
    diff -u "$root/crates/types/tests/tokenfactory/$app-force.tsv" "$work/$app-force.tsv"
    diff -u "$root/crates/types/tests/tokenfactory/$app-validate.tsv" "$work/$app-validate.tsv"
    test "$(wc -l <"$work/$app-authority.tsv")" -eq 15
    test "$(wc -l <"$work/$app.tsv")" -eq 24
    diff -u "$root/crates/types/tests/tokenfactory/$app.tsv" "$work/$app.tsv"
    test "$(wc -l <"$work/$app-create.tsv")" -eq 13
    diff -u "$root/crates/types/tests/tokenfactory/$app-create.tsv" "$work/$app-create.tsv"
    diff -u "$root/crates/types/tests/tokenfactory/$app-authority.tsv" "$work/$app-authority.tsv"
done
