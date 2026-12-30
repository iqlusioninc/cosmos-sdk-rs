#!/usr/bin/env bash
set -euo pipefail
# Run from the SDK workspace. Never modify an application's module files.
root="$PWD"
export GOWORK=off GOMAXPROCS=4 GOMEMLIMIT=8GiB GOEXPERIMENT=nojsonv2
# Use each application's Go 1.26 encoder. JSON v2 writes a different
# representation of invalid UTF-8 in the unsorted struct encoding.
mkdir -p "$root/target/ibc-vectors"
for project in celestia osmosis gaia; do
    export GOTOOLCHAIN=go1.26.10
    case "$project" in
        celestia) dir="$1" ;;
        osmosis) dir="$2" ;;
        gaia) dir="$3"; export GOTOOLCHAIN=go1.26.11 ;;
    esac
    work="$root/target/ibc-vectors/$project"
    mkdir -p "$work"
    cp "$dir/go.mod" "$dir/go.sum" "$work/"
    cp "$root/conformance/ibc/"{main,history,delay}.go "$work/"
    if [[ $project == gaia ]]; then
        sed -i 's|ibc-go/v8/|ibc-go/v10/|g;s/transfer.DenomTraceKey/transfer.DenomKey/g;s/CommitPacket(nil, p)/CommitPacket(p)/;s/d.BaseDenom/d.Base/g;s/d.GetFullDenomPath()/d.Path()/g' "$work/main.go" "$work/history.go" "$work/delay.go"
    fi
    version=8
    if [[ $project == gaia ]]; then version=10; fi
    cp "$root/conformance/ibc/v$version/delay.go" "$work/delay_client.go"
    cp "$root/conformance/ibc/v$version/receive.go" "$work/"
    (
        cd "$work"
        cp "$root/conformance/ibc/"{amounts,replay,recovery,client_status}_test.go .
        if [[ $version == 10 ]]; then
            sed -i 's|ibc-go/v8/|ibc-go/v10/|g' amounts_test.go replay_test.go recovery_test.go client_status_test.go
            sed -i 's|k.GetClientStatus(ctx, &cs, id)|k.GetClientStatus(ctx, id)|' client_status_test.go
        elif [[ $project == celestia ]]; then
            # ibc-go's test coordinator asks for 10,000 parts in its synthetic
            # LastBlockID. Celestia's consensus fixture limit is 2,049. Copy only
            # the testing package and give its test header one valid part.
            testdir=$(go list -mod=readonly -f '{{.Dir}}' github.com/cosmos/ibc-go/v8/testing)
            module=$(go list -mod=readonly -m -f '{{.Path}}')
            mkdir -p coordinator
            for src in "$testdir"/*.go; do
                if [[ $src != *_test.go ]]; then
                    cat "$src" >"coordinator/$(basename "$src")"
                fi
            done
            pattern='LastBlockID:.*MakeBlockID.*10_000'
            test "$(grep -c "$pattern" coordinator/chain.go)" -eq 1
            sed -i "/$pattern/s/10_000/1/" coordinator/chain.go
            sed -i "s|github.com/cosmos/ibc-go/v8/testing\"|$module/coordinator\"|" amounts_test.go replay_test.go recovery_test.go client_status_test.go
        fi
        # Run the module's unmodified private emitters with the pinned SDK.
        keeper=$(go list -mod=readonly -f "{{.Dir}}" "github.com/cosmos/ibc-go/v$version/modules/core/04-channel/keeper")
        # The Go cache stores sources read-only. Replace the generated
        # copy on repeated runs without changing the source file.
        cp -f "$keeper/events.go" event_emitters.go
        sed "s|ibc-go/v8/|ibc-go/v$version/|g" "$root/conformance/ibc/packet_events_test.go" >packet_events_test.go
        go test -mod=readonly -p 4 -count=1 event_emitters.go packet_events_test.go
        test "$(wc -l <packet-events.tsv)" -eq 20
        cmp "$root/crates/ibc/tests/packet-events-v$version.tsv" packet-events.tsv
        sed "s|ibc-go/v8/|ibc-go/v$version/|g" "$root/conformance/ibc/proof_arguments_test.go" >proof_arguments_test.go
        cp "$root/conformance/ibc/v$version/proof_path_test.go" proof_path_test.go
        go test -mod=readonly -p 4 -count=1 proof_arguments_test.go proof_path_test.go
        cmp "$root/crates/ibc/tests/proof-arguments-v$version.tsv" proof-arguments.tsv
        go test -mod=readonly -p 4 -count=1 amounts_test.go replay_test.go recovery_test.go client_status_test.go
        test "$(wc -l <client-status.tsv)" -eq 32
        cmp "$root/crates/ibc/tests/client-status.tsv" client-status.tsv
        test "$(wc -l <substitute.tsv)" -eq 8
        cmp "$root/crates/ibc/tests/substitute-v$version.tsv" substitute.tsv
        test "$(wc -l <recovery.tsv)" -eq 47
        cmp "$root/crates/ibc/tests/recovery-v$version.tsv" recovery.tsv
        test "$(wc -l <replay.tsv)" -eq 17
        cmp "$root/crates/ibc/tests/replay.tsv" replay.tsv
        test "$(wc -l <escrow.tsv)" -eq 5
        cmp "$root/crates/coins/tests/fixtures/escrow.tsv" escrow.tsv
        test "$(wc -l <amount.tsv)" -eq 6
        cmp "$root/crates/ibc/tests/amount-v$version.tsv" amount.tsv
    )
    (cd "$work" && go build -p 4 -mod=readonly -o vectors main.go receive.go history.go delay.go delay_client.go &&
        ./vectors basic >basic.tsv &&
        ./vectors clients >clients.tsv &&
        ./vectors client-ids >client-ids.tsv &&
        ./vectors acknowledgements >acknowledgements.tsv &&
        ./vectors ack-codec >ack-codec.tsv &&
        ./vectors ack-decode >ack-decode.tsv &&
        ./vectors denom-check >denom-check.tsv &&
        ./vectors transfer-check >transfer-check.tsv &&
        ./vectors heights >heights.tsv &&
        ./vectors revisions >revisions.tsv &&
        ./vectors blocks >blocks.tsv &&
        ./vectors delays >delays.tsv &&
        ./vectors identifiers >identifiers.tsv &&
        ./vectors history >history.tsv &&
        ./vectors pruning >pruning.tsv &&
        ./vectors receive >receive.tsv &&
        ./vectors send >send.tsv &&
        ./vectors refund >refund.tsv &&
        ./vectors >vectors.tsv && ./vectors traces >traces.tsv && ./vectors packets >packets.tsv &&
        ./vectors packet-json >packet-json.tsv &&
        ./vectors packet-module >packet-module.tsv &&
        ./vectors packet-struct >packet-struct.tsv &&
        ./vectors destinations >destinations.tsv &&
        ./vectors hashes >hashes.tsv && ./vectors prefix >prefix.txt)
    cmp "$root/crates/ibc/tests/heights.tsv" "$work/heights.tsv"
    test "$(wc -l <"$work/transfer-check.tsv")" -eq 84
    cmp "$root/crates/ibc/tests/transfer-check-v$version.tsv" "$work/transfer-check.tsv"
    test "$(wc -l <"$work/denom-check.tsv")" -eq 73
    cmp "$root/crates/ibc/tests/denom-check-v$version.tsv" "$work/denom-check.tsv"
    test "$(wc -l <"$work/ack-codec.tsv")" -eq 12
    test "$(wc -l <"$work/ack-decode.tsv")" -eq 58
    cmp "$root/crates/ibc/tests/ack-decode.tsv" "$work/ack-decode.tsv"
    cmp "$root/crates/ibc/tests/ack-codec-v$version.tsv" "$work/ack-codec.tsv"
    test "$(wc -l <"$work/acknowledgements.tsv")" -eq 27
    cmp "$root/crates/ibc/tests/acknowledgements-v$version.tsv" "$work/acknowledgements.tsv"
    test "$(wc -l <"$work/traces.tsv")" -eq 49
    test "$(wc -l <"$work/basic.tsv")" -eq 20
    test "$(wc -l <"$work/revisions.tsv")" -eq 24
    cmp "$root/crates/ibc/tests/revisions-v$version.tsv" "$work/revisions.tsv"
    test "$(wc -l <"$work/client-ids.tsv")" -eq 30
    cmp "$root/crates/ibc/tests/client-ids.tsv" "$work/client-ids.tsv"
    test "$(wc -l <"$work/clients.tsv")" -eq 20
    test "$(wc -l <"$work/packets.tsv")" -eq 44
    test "$(wc -l <"$work/destinations.tsv")" -eq 66
    cmp "$root/crates/ibc/tests/destinations.tsv" "$work/destinations.tsv"
    test "$(wc -l <"$work/hashes.tsv")" -eq 274
    cmp "$root/crates/ibc/tests/hashes.tsv" "$work/hashes.tsv"
    test "$(wc -l <"$work/receive.tsv")" -eq 100
    test "$(wc -l <"$work/refund.tsv")" -eq 100
    cmp "$root/crates/ibc/tests/refund-v$version.tsv" "$work/refund.tsv"
    prefix=02
    if [[ $version == 10 ]]; then prefix=03; fi
    test "$(cat "$work/prefix.txt")" = "$prefix"
    cmp "$root/crates/ibc/tests/basic-v$version.tsv" "$work/basic.tsv"
    cmp "$root/crates/ibc/tests/clients-v$version.tsv" "$work/clients.tsv"
    cmp "$root/crates/ibc/tests/packet-json-v$version.tsv" "$work/packet-json.tsv"
    cmp "$root/crates/ibc/tests/packet-json-v8.tsv" "$work/packet-module.tsv"
    if [[ $version == 8 ]]; then
        cmp "$root/crates/ibc/tests/packet-struct-v8.tsv" "$work/packet-struct.tsv"
    else
        # A concrete v10 packet retains five empty fields on JSON null.
        sed $'s/\tnil$/\t\t\t\t\t\tok/' "$work/packet-json.tsv" > "$work/concrete.tsv"
        cmp "$work/concrete.tsv" "$work/packet-struct.tsv"
    fi
    cmp "$root/crates/ibc/tests/packets-v$version.tsv" "$work/packets.tsv"
    cmp "$root/crates/ibc/tests/traces-v$version.tsv" "$work/traces.tsv"
    test "$(wc -l <"$work/vectors.tsv")" -eq 120
    cmp "$root/target/ibc-vectors/celestia/vectors.tsv" "$work/vectors.tsv"
    test "$(wc -l <"$work/history.tsv")" -eq 16
    test "$(wc -l <"$work/send.tsv")" -eq 12
    test "$(wc -l <"$work/identifiers.tsv")" -eq 28
    cmp "$root/crates/ibc/tests/identifiers-v$version.tsv" "$work/identifiers.tsv"
    cmp "$root/crates/ibc/tests/send-v$version.tsv" "$work/send.tsv"
    cmp "$root/crates/ibc/tests/history.tsv" "$work/history.tsv"
    test "$(wc -l <"$work/pruning.tsv")" -eq 18
    cmp "$root/crates/ibc/tests/pruning.tsv" "$work/pruning.tsv"
    test "$(wc -l <"$work/delays.tsv")" -eq 21
    test "$(wc -l <"$work/blocks.tsv")" -eq 16
    reference="$root/crates/ibc/tests/blocks-amd64.tsv"
    if [[ $(go env GOARCH) == amd64 ]]; then
        cmp "$reference" "$work/blocks.tsv"
    else
        # Outside uint64, the Go conversion is implementation dependent.
        # Exclude just those two inputs from the native comparison.
        portable() { grep -v -E '^(18446744073709550592|18446744073709551615)[[:space:]]1[[:space:]]' "$1"; }
        cmp <(portable "$reference") <(portable "$work/blocks.tsv")
    fi
    cmp "$root/crates/ibc/tests/delays.tsv" "$work/delays.tsv"
    echo "$project matches"
done
for project in celestia osmosis gaia; do
    version=8
    if [[ $project == gaia ]]; then version=10; fi
    cmp "$root/crates/ibc/tests/receive-v$version.tsv" "$root/target/ibc-vectors/$project/receive.tsv"
done
