#!/usr/bin/env bash
# Exercise the selected packet-forward code with each Go application's module graph.
set -euo pipefail
root="$PWD"
export GOWORK=off GOMAXPROCS=3 GOMEMLIMIT=6GiB GOEXPERIMENT=nojsonv2
module=github.com/cosmos/ibc-apps/middleware/packet-forward-middleware

# Two float64 inputs exceed the signed integer range. Upstream Go defines
# that conversion per architecture. The Celestia fork rejects both inputs.
portable() {
    awk -F '\t' '$1 != "timeout" || ($2 != "39323233333732303336383534373735383038" && $2 != "2d31653230")' "$1"
}

projects=(celestia osmosis gaia celestia12)
if (( $# >= 5 )); then projects+=(upgrade); fi
if (( $# >= 6 )); then projects+=(legacy celestia4 celestia5); fi
for project in "${projects[@]}"; do
    export GOTOOLCHAIN=go1.26.10
    version=v8.2.0; major=v8; effective="$module"
    profile=upstream-amd64
    case "$project" in
        legacy) dir="$6/v1-oracle"; host=celestiaorg/ibc-go/v6@v6.3.0; version=v6.1.2; major=v6 ;;
        celestia4|celestia5) dir="$6/v${project#celestia}-oracle"; host=cosmos/ibc-go/v8@v8.7.0 ;;
        celestia) dir="$1"; host=celestiaorg/ibc-go/v8@v8.7.2 ;;
        osmosis) dir="$2"; host=cosmos/ibc-go/v8@v8.8.0 ;;
        gaia) dir="$3"; host=cosmos/ibc-go/v10@v10.7.0; version=v10.6.0; major=v10; export GOTOOLCHAIN=go1.26.11 ;;
        celestia12|upgrade)
            dir="${4:-$1/../pfm-fork}"
            effective=github.com/celestiaorg/ibc-apps/middleware/packet-forward-middleware
            version=v8.2.1-celestia
            profile=celestia
            host=celestiaorg/ibc-go/v8@v8.7.3
            if [[ $project == upgrade ]]; then
                export GOTOOLCHAIN=go1.26.12
                dir="$5"
                host=celestiaorg/ibc-go/v8@v8.8.0-celestia
            fi
            ;;
    esac
    work="$root/target/forward-vectors/$project"
    mkdir -p "$work"
    install -m 0644 "$dir/go.mod" "$dir/go.sum" "$work/"
    (
        cd "$work"
        identity='{{with .Replace}}{{.Path}}@{{.Version}}{{else}}{{.Path}}@{{.Version}}{{end}}'
        test "$(go list -mod=readonly -m -f "$identity" "$module/$major")" = "$effective/$major@$version"
        linked=$(go list -mod=readonly -m -f "$identity" "github.com/cosmos/ibc-go/$major")
        fixture=$project
        if [[ $project == celestia4 || $project == celestia5 ]]; then
            fixture=v8.7.0
        fi
        # The standalone oracle can also follow the upgraded host.
        if [[ $project == celestia12 && $linked == github.com/celestiaorg/ibc-go/v8@v8.8.0-celestia ]]; then
            fixture=upgrade
        else
            test "$linked" = "github.com/$host"
        fi
        if [[ $project == legacy ]]; then
            test "$(go list -mod=readonly -m -f "$identity" github.com/celestiaorg/celestia-app/v3)" = "github.com/celestiaorg/celestia-app/v3@v3.13.0"
            # Only the receive decision is shared with this keeper.
            go run -p 3 -mod=readonly "$root/conformance/forward/legacy/main.go" >validate.tsv
            cmp validate.tsv "$root/crates/ibc/tests/validate-v6.tsv"
            exit 0
        fi
        if [[ $project == upgrade ]]; then
            test "$(go list -mod=readonly -m -f "$identity" github.com/cosmos/cosmos-sdk)" = "github.com/celestiaorg/cosmos-sdk@v0.53.11"
        fi
        # Ask each real keeper which channel states reach the next check.
        sed "s|/v8/|/$major/|g" "$root/conformance/forward/channel/main.go" >channel.go
        cp "$root/conformance/forward/channel/$major.go" keeper.go
        go run -p 3 -mod=readonly channel.go keeper.go >channel.tsv
        cmp channel.tsv "$root/crates/ibc/tests/inbound-$major.tsv"
        sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/rules/main.go" >rules.go
        sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/metadata/main.go" >metadata.go
        go run -p 3 -mod=readonly metadata.go >metadata.tsv
        test "$(wc -l <metadata.tsv)" -eq 43
        cmp metadata.tsv "$root/crates/ibc/tests/metadata-${profile%-amd64}.tsv"
        sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/validate/main.go" >validate.go
        go run -p 3 -mod=readonly validate.go >validate.tsv
        test "$(wc -l <validate.tsv)" -eq 26
        cmp validate.tsv "$root/crates/ibc/tests/validate-$fixture.tsv"
        # Only rejected routes return an immediate error acknowledgement.
        # Both Celestia fork graphs return the same bytes but log different hosts.
        acks=$fixture
        if [[ $profile == celestia ]]; then acks=fork; fi
        if [[ $major == v10 ]]; then
            sed -e 's|/v8/|/v10/|g' -e 's/OnRecvPacket(ctx, packet/OnRecvPacket(ctx, "ics20-1", packet/' \
                "$root/conformance/forward/ack/main.go" >ack.go
        else
            cp "$root/conformance/forward/ack/main.go" ack.go
        fi
        go run -p 3 -mod=readonly ack.go <validate.tsv >commitments.txt
        cmp commitments.txt "$root/crates/ibc/tests/forward-acks-$acks.txt"
        # v10 takes a KVStoreService in place of the older StoreKey.
        if [[ $major == v10 ]]; then
            sed -e 's@/v8/@/v10/@g' \
                -e '/"github.com\/cosmos\/cosmos-sdk\/testutil"/a\ "github.com/cosmos/cosmos-sdk/runtime"' \
                -e 's/NewKeeper(cdc, key,/NewKeeper(cdc, runtime.NewKVStoreService(key),/' \
                "$root/conformance/forward/retry/main.go" >retry.go
        else
            cp "$root/conformance/forward/retry/main.go" retry.go
        fi
        go run -p 3 -mod=readonly retry.go >retry.tsv
        cmp retry.tsv "$root/crates/ibc/tests/retry-${profile%-amd64}.tsv"
        # Record the exact in-flight value committed by the keeper after Transfer.
        src="$root/conformance/forward/transfer/main.go"
        transfers=v8
        if [[ $major == v10 ]]; then
            transfers=v10
            sed -e 's@/v8/@/v10/@g' \
                -e '/"github.com\/cosmos\/cosmos-sdk\/testutil"/a\ "github.com/cosmos/cosmos-sdk/runtime"' \
                -e 's/NewKeeper(cdc, key,/NewKeeper(cdc, runtime.NewKVStoreService(key),/' \
                "$src" >transfer.go
        else
            if [[ $profile == celestia ]]; then transfers=fork; fi
            cp "$src" transfer.go
        fi
        go run -p 3 -mod=readonly transfer.go >transfer.tsv
        test "$(wc -l <transfer.tsv)" -eq 7
        cmp transfer.tsv "$root/crates/ibc/tests/forward-transfer-$transfers.tsv"
        # v10 also removes channel capabilities from the acknowledgement API.
        if [[ $major == v10 ]]; then
            sed -e 's@/v8/@/v10/@g' \
                -e '/"github.com\/cosmos\/cosmos-sdk\/testutil"/a\ "github.com/cosmos/cosmos-sdk/runtime"' \
                -e 's/NewKeeper(cdc, key,/NewKeeper(cdc, runtime.NewKVStoreService(key),/' \
                -e '/capability "github.com/d' -e '/func .* LookupModuleByChannel(/,/^}/d' \
                -e 's/_ \*capability.Capability, //' \
                "$root/conformance/forward/refund/main.go" >refund.go
        else
            cp "$root/conformance/forward/refund/main.go" refund.go
        fi
        go run -p 3 -mod=readonly refund.go >refund.tsv
        cmp refund.tsv "$root/crates/ibc/tests/forward-refund-$major.tsv"
        go run -p 3 -mod=readonly refund.go ack >disposition.tsv
        cmp disposition.tsv "$root/crates/ibc/tests/forward-disposition-$major.tsv"
        go run -p 3 -mod=readonly rules.go >rules.tsv
        test "$(wc -l <rules.tsv)" -eq 54
        reference="$root/crates/ibc/tests/memo-$profile.tsv"
        if [[ $profile == celestia || $(go env GOARCH) == amd64 ]]; then
            cmp rules.tsv "$reference"
        else
            cmp <(portable rules.tsv) <(portable "$reference")
        fi
        if [[ $profile != celestia ]]; then
            sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/main.go" >main.go
            sed "s|middleware/v8/|middleware/$major/|g" "$root/conformance/forward/next/main.go" >next.go
            go run -p 3 -mod=readonly main.go >checks.tsv
            go run -p 3 -mod=readonly next.go >next.tsv
            test "$(wc -l <checks.tsv)" -eq 46
            cmp checks.tsv "$root/crates/ibc/tests/forward.tsv"
            cmp next.tsv "$root/crates/ibc/tests/forward-next.tsv"
        fi
    )
    echo "$project agrees"
done
