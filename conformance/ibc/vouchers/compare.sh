#!/usr/bin/env bash
# Exercise first and repeat receipts with each application's IBC dependency.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
src="$root/conformance/ibc/vouchers"
for project in celestia osmosis gaia v12; do
    work="$root/target/vouchers/$project"
    sdk_module "$project" "$work" "$@"
    version=8
    if [[ "$project" == gaia ]]; then version=10; fi
    sed "s|ibc-go/v8/|ibc-go/v$version/|g" "$src/main.go" > "$work/main.go"
    cp "$src/v$version.go" "$work/receive.go"
    (
        cd "$work"
        go run -p 3 -mod=readonly main.go receive.go >vouchers.tsv
    )
    test "$(wc -l <"$work/vouchers.tsv")" -eq 24
    cmp "$root/crates/ibc/tests/vouchers-v$version.tsv" "$work/vouchers.tsv"
done
go run -p 2 -mod=readonly "$src/upper.go" > "$root/target/vouchers/upper.rs"
cmp "$root/crates/ibc/src/transfer/voucher/upper.rs" "$root/target/vouchers/upper.rs"
