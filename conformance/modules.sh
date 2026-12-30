#!/usr/bin/env bash
# Read the effective module identities from existing application checkouts.
set -euo pipefail
export GOWORK=off GOMAXPROCS=2 GOMEMLIMIT=3GiB GOEXPERIMENT=nojsonv2
root=$PWD
work="$root/target/module-versions"
mkdir -p "$work"

modules() {
    local label=$1 dir=$2 major=$3 wasm=$4
    local format='{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}'
    local sdk ibc evidence pfm contract=- factory=-
    (
        cd "$dir"
        sdk=$(go list -mod=readonly -m -f "$format" github.com/cosmos/cosmos-sdk)
        ibc=$(go list -mod=readonly -m -f "$format" "github.com/cosmos/ibc-go/v$major")
        pfm=$(go list -mod=readonly -m -f "$format" "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v$major")
        if [[ $label == celestia-v1 ]]; then
            # v0.46 ships x/evidence in the SDK module. Read its owning
            # module from Go so a future split cannot go unnoticed.
            evidence=$(go list -mod=readonly -f "{{with .Module}}$format{{end}}" github.com/cosmos/cosmos-sdk/x/evidence)
        else
            evidence=$(go list -mod=readonly -m -f "$format" cosmossdk.io/x/evidence)
        fi
        if [[ $wasm == yes ]]; then
            contract=$(go list -mod=readonly -m -f "$format" github.com/CosmWasm/wasmd)
        else
            # A new direct wasmd dependency requires reviewing this profile.
            if grep -Eq '^[[:space:]]*(require[[:space:]]+)?github.com/CosmWasm/wasmd[[:space:]]+' go.mod; then
                echo "unexpected wasmd dependency in $label" >&2
                exit 1
            fi
        fi
        case "$label" in
            osmosis-v33)
                # The keeper is part of the main module, which has no Go
                # dependency version. Read its exact checkout tag instead.
                path=$(go list -mod=readonly -m -f '{{.Path}}')
                tag=$(git describe --tags --exact-match HEAD)
                test -d x/tokenfactory/keeper
                factory="$path@$tag"
                ;;
            gaia-v29)
                factory=$(go list -mod=readonly -m -f "$format" github.com/cosmos/tokenfactory)
                ;;
            *)
                if grep -Eq '^[[:space:]]*(require[[:space:]]+)?github.com/cosmos/tokenfactory[[:space:]]+' go.mod; then
                    echo "unexpected token factory dependency in $label" >&2
                    exit 1
                fi
                ;;
        esac
        printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$label" "$sdk" "$ibc" "$evidence" "$contract" "$pfm" "$factory"
    )
}

{
    export GOTOOLCHAIN=go1.26.10
    modules celestia-v1 "$1/v1-oracle" 6 no
    for v in 4 5 6 8 9 10 11; do
        modules "celestia-v$v" "$1/v$v-oracle" 8 no
    done
    modules osmosis-v33 "$2" 8 yes
    export GOTOOLCHAIN=go1.26.11
    modules gaia-v29 "$3" 10 yes
} > "$work/modules.tsv"

cmp "$work/modules.tsv" crates/version/tests/modules.tsv
