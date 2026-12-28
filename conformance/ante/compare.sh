#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
export GOWORK=off GOMAXPROCS=3 GOMEMLIMIT=6GiB GOEXPERIMENT=nojsonv2
for project in celestia osmosis gaia legacy v4 v5 v6 v7 v8 v9; do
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
    esac
    work="$root/target/ante-vectors/$project"
    mkdir -p "$work"
    install -m 0644 "$dir/go.mod" "$dir/go.sum" "$work/"
    cp "$root/conformance/ante/main.go" "$root/conformance/ante/$keeper" "$work/"
    store=store.go
    if [[ "$project" == legacy ]]; then store=legacy/store.go; fi
    cp "$root/conformance/ante/accounts/main.go" "$work/accounts.go"
    cp "$root/conformance/ante/accounts/$store" "$root/conformance/ante/accounts/index.go" "$work/"
    (
        cd "$work"
        # Celestia has no v7 oracle. Change only the SDK in our copy of v8.
        if [[ "$project" == v7 ]]; then
            go mod edit -replace=github.com/cosmos/cosmos-sdk="$version"
            go mod download github.com/cosmos/cosmos-sdk
        fi
        test "$(go list -mod=readonly -m -f '{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' github.com/cosmos/cosmos-sdk)" = "$version"
        go run -p 3 -mod=readonly main.go keeper.go >checks.tsv
        go run -p 3 -mod=readonly accounts.go store.go index.go >accounts.tsv
        grep -v '^index' accounts.tsv >numbers.tsv
        grep '^index' accounts.tsv | cut -f2- >indexes.tsv
    )
    test "$(wc -l <"$work/checks.tsv")" -eq 144
    test "$(wc -l <"$work/numbers.tsv")" -eq 90
    test "$(wc -l <"$work/indexes.tsv")" -eq 36
    echo "$version produced 144 ante decisions, 90 account-number and 36 index traces"
done
for project in osmosis v4 v5 v6 v7 v8 v9; do
    cmp "target/ante-vectors/$project/checks.tsv" target/ante-vectors/celestia/checks.tsv
done
paste target/ante-vectors/celestia/checks.tsv target/ante-vectors/gaia/checks.tsv \
    target/ante-vectors/legacy/checks.tsv | awk -F '\t' '
    BEGIN { OFS="\t" }
    $1!=$6 || $1!=$11 || $2!=$7 || $2!=$12 || $3!=$8 || $3!=$13 { exit 1 }
    $1=="memo" { if ($4!=$9 || $5!=$10 || $5!=$15) exit 1; print $1,$2,$3,$4,$14,$5; next }
    { if ($4!=$9 || $4!=$14 || $5!=$15) exit 1; print $1,$2,$3,$4,$5,$10 }
    ' >target/ante-vectors/checks.tsv
cmp target/ante-vectors/checks.tsv crates/types/tests/fixtures/ante.tsv
for project in gaia v4 v5 v6 v7 v8 v9; do
    cmp "target/ante-vectors/$project/numbers.tsv" target/ante-vectors/celestia/numbers.tsv
done
for project in legacy osmosis celestia; do
    cmp "target/ante-vectors/$project/numbers.tsv" "crates/store/tests/fixtures/numbers-$project.tsv"
done

for project in osmosis gaia v4 v5 v6 v7 v8 v9; do
    cmp "target/ante-vectors/$project/indexes.tsv" target/ante-vectors/celestia/indexes.tsv
done
for project in legacy celestia; do
    cmp "target/ante-vectors/$project/indexes.tsv" "crates/store/tests/fixtures/indexes-$project.tsv"
done
