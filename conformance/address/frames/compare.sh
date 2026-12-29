#!/usr/bin/env bash
# Pass the Celestia conformance directory, Osmosis, Gaia and celestia-app v12.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
out="$root/target/address-frames"
mkdir -p "$out"
: >"$out/frames.tsv"
: >"$out/codec.tsv"
for project in legacy v4 v5 v6 v7 v8 v9 celestia osmosis gaia upgrade; do
    work="$out/$project"
    if [[ "$project" == upgrade ]]; then
        export GOTOOLCHAIN=go1.26.12
        mkdir -p "$work"
        install -m 0644 "$4/go.mod" "$4/go.sum" "$work/"
    else
        sdk_module "$project" "$work" "$@"
    fi
    (
        cd "$work"
        sdk=$(go list -mod=readonly -m -f '{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' github.com/cosmos/cosmos-sdk)
        go run -p 3 -mod=readonly "$root/conformance/address/frames/main.go" |
            awk -v sdk="$sdk" '{print sdk "\t" $0}'
        if [[ "$project" != legacy ]]; then
            go run -p 3 -mod=readonly "$root/conformance/address/frames/codec/main.go" |
                awk -v sdk="$sdk" '{print sdk "\t" $0}' >>"$out/codec.tsv"
        fi
    ) >>"$out/frames.tsv"
done
cmp "$out/frames.tsv" crates/types/tests/fixtures/address-frames.tsv
cmp "$out/codec.tsv" crates/types/tests/fixtures/address-codec-frames.tsv
echo "Verified printable address errors for eleven SDK releases."
