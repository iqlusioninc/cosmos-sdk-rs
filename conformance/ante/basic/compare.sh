#!/usr/bin/env bash
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}"; do
    work="$root/target/ante-basic/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/ante/basic/main.go" "$root/conformance/ante/basic/$keeper" "$work/"
    (
        cd "$work"
        go run -p 3 -mod=readonly main.go keeper.go >basic.tsv
    )
    test "$(wc -l <"$work/basic.tsv")" -eq 271
    echo "$version produced 271 transaction validation cases"
done
for project in v4 v5 v6 v7 v8 v9 osmosis gaia; do
    cmp "target/ante-basic/$project/basic.tsv" target/ante-basic/celestia/basic.tsv
done
paste target/ante-basic/celestia/basic.tsv target/ante-basic/legacy/basic.tsv | awk -F '\t' '
    BEGIN { OFS="\t" }
    NF != 10 || $1!=$6 || $2!=$7 || $3!=$8 || $4!=$9 {exit 1}
    {print $1,$2,$3,$4,$5,$10}
' >target/ante-basic/basic.tsv
cmp target/ante-basic/basic.tsv crates/types/tests/fixtures/basic.tsv
