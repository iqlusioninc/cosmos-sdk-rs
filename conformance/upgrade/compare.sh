#!/usr/bin/env bash
# Supply the celestia-app checkout used to record the v12 upgrade.
set -euo pipefail
root="$PWD"
export GOTOOLCHAIN=go1.26.12 GOWORK=off GOMAXPROCS=3 GOMEMLIMIT=6GiB GOEXPERIMENT=nojsonv2
work="$root/target/upgrade-vectors"
mkdir -p "$work"
install -m 0644 "$1/go.mod" "$1/go.sum" "$work/"
cd "$work"

module() {
    go list -mod=readonly -m -f '{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}' "$1"
}
sdk=$(module github.com/cosmos/cosmos-sdk)
ibc=$(module github.com/cosmos/ibc-go/v8)
evidence=$(module cosmossdk.io/x/evidence)
pfm=$(module github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8)
if grep -q 'github.com/CosmWasm/wasmd ' go.mod; then
    echo "Unexpected wasmd dependency" >&2
    exit 1
fi
if grep -Eq '^[[:space:]]*(require[[:space:]]+)?github.com/cosmos/tokenfactory[[:space:]]+' go.mod; then
    echo "Unexpected token factory dependency" >&2
    exit 1
fi
printf 'celestia-v12\t%s\t%s\t%s\t-\t%s\t-\n' "$sdk" "$ibc" "$evidence" "$pfm" >upgrade.tsv
cmp upgrade.tsv "$root/crates/version/tests/upgrade.tsv"

go run -p 3 -mod=readonly "$root/conformance/ante/"{main,keeper}.go >ante.tsv
# Same height boundary as Gaia, same timestamp support as Celestia v11.
awk -F '\t' 'BEGIN { OFS="\t" }
    NF!=6 { exit 1 }
    { print $1,$2,$3,$4,($1=="timestamp" ? $5 : $6) }
' "$root/crates/types/tests/fixtures/ante.tsv" | cmp - ante.tsv

coins="$root/crates/coins/tests/fixtures"
go run -p 3 -mod=readonly "$root/conformance/distribution/"{main,keeper,payout,accrual,schedule}.go >keeper.tsv
test "$(wc -l <keeper.tsv)" -eq 144
cut -f1-5,8-9,12-13 "$coins/periods.tsv" | cmp - <(head -n 25 keeper.tsv)
awk -v sdk="$sdk" 'NR>=53 && NR<=54 {print sdk "\t" $0}' keeper.tsv | cmp - "$coins/withdrawal-lookup-upgrade.tsv"
awk -v sdk="$sdk" 'NR>=80 && NR<=85 {print sdk "\t" $0}' keeper.tsv | cmp - "$coins/schedule-upgrade.tsv"

cap=$(go run -p 3 -mod=readonly "$root/conformance/staking/cap/main.go")
printf '%s\t%s\n' "$sdk" "$cap" | cmp - "$coins/commission-caps-upgrade.tsv"
go run -p 3 -mod=readonly "$root/conformance/staking/"{main,keeper,entries,powers,signing,descriptions,creation}.go creations |
    cmp - "$coins/create-60.tsv"
echo "Verified $sdk, $ibc, $evidence and v12 ante, distribution and staking decisions."
