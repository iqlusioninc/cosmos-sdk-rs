#!/usr/bin/env bash
# Run from either Go application checkout. Output stays under the supplied work directory.
set -euo pipefail
base="$(cd "$(dirname "$0")" && pwd)"
work="$1"
mkdir -p "$work"
work="$(cd "$work" && pwd)"
case "$2" in
  gaia) expected=v0.60.11 ;;
  osmosis) expected=v0.54.12 ;;
  *) echo 'Choose gaia or osmosis' >&2; exit 1 ;;
esac
export GOWORK=off
module=github.com/CosmWasm/wasmd
actual="$(go list -mod=readonly -m -f '{{.Version}}' "$module")"
test "$expected" = "$actual"
keeper="$(go list -mod=readonly -m -f '{{.Dir}}' "$module")/x/wasm/keeper"
cp "$keeper/api.go" "$work/api.go"
cp "$base/address_test.go" "$work/address_test.go"
cp "$base/$2.go.txt" "$work/config_test.go"
export COSMOS_WASMD_OUT="$work/$2.tsv"
go test -mod=readonly -count=1 "$work/api.go" "$work/address_test.go" "$work/config_test.go"
