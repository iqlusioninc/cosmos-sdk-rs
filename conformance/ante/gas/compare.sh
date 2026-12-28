#!/usr/bin/env bash
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
for project in "${sdk_projects[@]}"; do
    work="$root/target/ante-gas/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/ante/gas/main.go" "$root/conformance/ante/gas/$keeper" "$work/"
    (
        cd "$work"
        go run -p 3 -mod=readonly main.go keeper.go >charges.tsv
    )
    test "$(wc -l <"$work/charges.tsv")" -eq 39
    echo "$version produced 12 signature and 27 transaction size cases"
done
for project in osmosis legacy v4 v5 v6 v7 v8 v9; do
    cmp "target/ante-gas/$project/charges.tsv" target/ante-gas/celestia/charges.tsv
done
# Record both outcomes for signature checks. The charge and descriptor
# must agree, including when the verification key is rejected.
paste target/ante-gas/celestia/charges.tsv target/ante-gas/gaia/charges.tsv | awk -F '\t' '
    BEGIN { OFS="\t" }
    $1=="verify" && NF==14 {
        for (i=1;i<=6;i++) if (("x" $i)!=("x" $(i+7))) exit 1
        print $1,$2,$3,$4,$5,$6,$7,$14
        next
    }
    $1=="size" && NF==16 {
        for (i=1;i<=8;i++) if (("x" $i)!=("x" $(i+8))) exit 1
        print $1,$2,$3,$4,$5,$6,$7,$8
        next
    }
    { exit 1 }
    ' >target/ante-gas/charges.tsv
cmp target/ante-gas/charges.tsv crates/gas/tests/fixtures/ante.tsv
