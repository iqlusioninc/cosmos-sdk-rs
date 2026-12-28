#!/usr/bin/env bash
# Pass the Osmosis and Gaia Go checkouts used for the SDK comparisons.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
out="$root/target/comet-vectors"
for project in osmosis gaia; do
    work="$out/$project"
    sdk_module "$project" "$work" "" "$@"
    cp conformance/comet/main.go "$work/"
    (
        cd "$work"
        module=github.com/cometbft/cometbft
        test "$(go list -mod=readonly -m -f '{{if .Replace}}{{.Replace.Path}}@{{.Replace.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' "$module")" = "$module@v0.38.27"
        go run -p 3 -mod=readonly main.go >roots.tsv
        test "$(wc -l <roots.tsv)" -eq 7
    )
    cmp "$work/roots.tsv" crates/comet/tests/fixtures/roots.tsv
    echo "$project matched all seven CometBFT transaction roots"
done
