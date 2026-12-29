#!/usr/bin/env bash
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}"; do
    work="$root/target/signing-body/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/signing/body/main.go" "$work/"
    (
        cd "$work"
        go run -p 3 -mod=readonly main.go >body.tsv
    )
    test "$(wc -l <"$work/body.tsv")" -eq 52
    echo "$version produced 52 transaction field cases"
done
for project in legacy v4 v5 v6 v7 v8 v9 osmosis; do
    cmp "target/signing-body/$project/body.tsv" target/signing-body/celestia/body.tsv
done
paste target/signing-body/celestia/body.tsv target/signing-body/gaia/body.tsv | awk -F '\t' '
    BEGIN { OFS="\t" }
    NF != 8 || $1!=$5 || $2!=$6 || $3!=$7 {exit 1}
    {print $1,$2,$3,$4,$8}
' >target/signing-body/body.tsv
cmp target/signing-body/body.tsv crates/signing/tests/fixtures/body.tsv
