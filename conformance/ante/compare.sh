#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}"; do
    work="$root/target/ante-vectors/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/ante/main.go" "$root/conformance/ante/$keeper" "$work/"
    store=store.go
    if [[ "$project" == legacy ]]; then store=legacy/store.go; fi
    cp "$root/conformance/ante/accounts/main.go" "$work/accounts.go"
    cp "$root/conformance/ante/accounts/$store" "$root/conformance/ante/accounts/index.go" "$work/"
    (
        cd "$work"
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
