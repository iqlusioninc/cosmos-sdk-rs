#!/usr/bin/env bash
# Source this helper to run keeper comparisons against the same module
# selections. sdk_module sets version and keeper for the selected project.
export GOWORK=off GOMAXPROCS=3 GOMEMLIMIT=6GiB GOEXPERIMENT=nojsonv2
sdk_projects=(celestia osmosis gaia legacy v4 v5 v6 v7 v8 v9)

sdk_module() {
    local project=$1 work=$2 dir
    shift 2
    export GOTOOLCHAIN=go1.26.10
    keeper=keeper.go
    case "$project" in
        celestia) dir="$1/v11-oracle"; version=github.com/celestiaorg/cosmos-sdk@v0.52.12 ;;
        osmosis) dir="$2"; version=github.com/osmosis-labs/cosmos-sdk@v0.50.14-v30-osmo ;;
        gaia) dir="$3"; version=github.com/cosmos/cosmos-sdk@v0.53.9; export GOTOOLCHAIN=go1.26.11 ;;
        legacy) dir="$1/v1-oracle"; version=github.com/celestiaorg/cosmos-sdk@v1.31.2-sdk-v0.46.16; keeper=legacy/keeper.go ;;
        v4) dir="$1/v4-oracle"; version=github.com/celestiaorg/cosmos-sdk@v1.29.4-sdk-v0.50.14 ;;
        v5) dir="$1/v5-oracle"; version=github.com/celestiaorg/cosmos-sdk@v1.31.0-sdk-v0.50.14 ;;
        v6) dir="$1/v6-oracle"; version=github.com/celestiaorg/cosmos-sdk@v0.51.8 ;;
        v7) dir="$1/v8-oracle"; version=github.com/celestiaorg/cosmos-sdk@v0.52.1 ;;
        v8) dir="$1/v8-oracle"; version=github.com/celestiaorg/cosmos-sdk@v0.52.6 ;;
        v9) dir="$1/v9-oracle"; version=github.com/celestiaorg/cosmos-sdk@v0.52.8 ;;
        v12) dir="${4:?pass the Celestia v12 checkout}"; version=github.com/celestiaorg/cosmos-sdk@v0.53.11; export GOTOOLCHAIN=go1.26.12 ;;
        *) echo "Unknown SDK project $project" >&2; return 1 ;;
    esac
    mkdir -p "$work"
    install -m 0644 "$dir/go.mod" "$dir/go.sum" "$work/"
    (
        cd "$work"
        # Celestia has no v7 oracle. Change only the SDK in our copy of v8.
        if [[ "$project" == v7 ]]; then
            go mod edit -replace=github.com/cosmos/cosmos-sdk="$version"
            go mod download github.com/cosmos/cosmos-sdk
        fi
        test "$(go list -mod=readonly -m -f '{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' github.com/cosmos/cosmos-sdk)" = "$version"
    )
}
