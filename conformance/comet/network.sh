#!/usr/bin/env bash
# Run from the SDK root with a checkout of CometBFT v0.38.27.
set -euo pipefail
umask 077
root=$PWD
fixtures=$root/crates/comet-network/testdata
cargo build --locked -p cosmos-sdk-comet-network --example validator
target=$(cd "${CARGO_TARGET_DIR:-target}" && pwd)
run=$(mktemp -d "$target/comet-network.XXXXXXXX")
trap 'rm -rf -- "$run"' EXIT
(
    cd "$1"
    GOWORK=off go build -mod=readonly -o "$run/go-validator" "$fixtures/validator.go"
)
for scenario in mixed evidence discovery; do
    echo "CometBFT $scenario"
    bash "$fixtures/$scenario.sh" "$target/debug/examples/validator" "$run/go-validator" "$run/$scenario"
done
