#!/usr/bin/env bash
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}"; do
    work="$root/target/signers/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/signing/signers/main.go" "$root/conformance/signing/signers/$keeper" "$work/"
    (
        cd "$work"
        go run -p 3 -mod=readonly main.go keeper.go >signers.tsv
    )
    test "$(wc -l <"$work/signers.tsv")" -eq 48
    echo "$version produced 48 signer lists"
done
for project in v4 v5 v6 v7 v8 v9 osmosis gaia; do
    cmp "target/signers/$project/signers.tsv" target/signers/celestia/signers.tsv
done
paste target/signers/celestia/signers.tsv target/signers/legacy/signers.tsv | awk -F '\t' '
    BEGIN { OFS="\t" }
    NF != 6 || $1!=$4 || $2!=$5 {exit 1}
    function field(s) {return s=="" ? "-" : s}
    {print field($1),field($2),field($3),field($6)}
' >target/signers/signers.tsv
cmp target/signers/signers.tsv crates/signing/tests/fixtures/signers.tsv
