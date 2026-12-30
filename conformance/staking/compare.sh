#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
out="$root/target/staking-vectors"
mkdir -p "$out"
: >"$out/commission-caps.tsv"
for project in "${sdk_projects[@]}"; do
    work="$out/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/staking/main.go" "$root/conformance/staking/entries.go" "$root/conformance/staking/powers.go" "$root/conformance/staking/signing.go" "$root/conformance/staking/descriptions.go" "$root/conformance/staking/creation.go" "$work/"
    cp "$root/conformance/staking/$keeper" "$work/"
    (
        cd "$work"
        go build -p 3 -mod=readonly -o vectors main.go keeper.go entries.go powers.go signing.go descriptions.go creation.go
        case "$project" in
            legacy|osmosis|gaia) ;;
            *)
                cap=$(go run -p 3 -mod=readonly "$root/conformance/staking/cap/main.go")
                printf '%s\t%s\n' "$version" "$cap" >>"$out/commission-caps.tsv"
                ;;
        esac
        ./vectors dequeue >dequeue.tsv
        test "$(wc -l <dequeue.tsv)" -eq 24
        ./vectors creations >creations.tsv
        test "$(wc -l <creations.tsv)" -eq 43
        ./vectors edits >edits.tsv
        test "$(wc -l <edits.tsv)" -eq 28
        ./vectors descriptions >descriptions.tsv
        test "$(wc -l <descriptions.tsv)" -eq 62
        ./vectors unjail >unjail.tsv
        test "$(wc -l <unjail.tsv)" -eq 52
        ./vectors slashing-params >slashing-params.tsv
        test "$(wc -l <slashing-params.tsv)" -eq 63
        if [[ "$project" != legacy ]]; then
            ./vectors slashing-nil >slashing-nil.tsv
            test "$(wc -l <slashing-nil.tsv)" -eq 4
        fi
        ./vectors downtime-penalties >downtime-penalties.tsv
        ./vectors downtime >downtime.tsv
        test "$(wc -l <downtime.tsv)" -eq 24
        ./vectors signing-info >signing-info.tsv
        test "$(wc -l <signing-info.tsv)" -eq 16
        ./vectors ranked >ranked.tsv
        test "$(wc -l <ranked.tsv)" -eq 24
        ./vectors selection >selection.tsv
        test "$(wc -l <selection.tsv)" -eq 14
        ./vectors powers >powers.tsv
        test "$(wc -l <powers.tsv)" -eq 9
        ./vectors entries >entries.tsv
        test "$(wc -l <entries.tsv)" -eq 18
        ./vectors unbonding-slashes >unbonding-slashes.tsv
        test "$(wc -l <unbonding-slashes.tsv)" -eq 50
        ./vectors redelegation-slashes >redelegation-slashes.tsv
        test "$(wc -l <redelegation-slashes.tsv)" -eq 54
        ./vectors last-share >last-share.tsv
        test "$(wc -l <last-share.tsv)" -eq 18
        ./vectors charges >charges.tsv
        test "$(wc -l <charges.tsv)" -eq 32
        ./vectors slashes >slashes.tsv
        test "$(wc -l <slashes.tsv)" -eq 24
        ./vectors removals >removals.tsv
        test "$(wc -l <removals.tsv)" -eq 8
        ./vectors completions >completions.tsv
        test "$(wc -l <completions.tsv)" -eq 10
        ./vectors commissions >commissions.tsv
        test "$(wc -l <commissions.tsv)" -eq 22
        ./vectors unbonding-limit >unbonding-limit.tsv
        test "$(wc -l <unbonding-limit.tsv)" -eq 10
        ./vectors self-delegation >self-delegation.tsv
        test "$(wc -l <self-delegation.tsv)" -eq 28
        ./vectors pools >pools.tsv
        test "$(wc -l <pools.tsv)" -eq 32
        ./vectors prerequisites >prerequisites.tsv
        test "$(wc -l <prerequisites.tsv)" -eq 9
        ./vectors delegations >delegations.tsv
        test "$(wc -l <delegations.tsv)" -eq 4
        ./vectors validator-indexes >validator-indexes.tsv
        test "$(wc -l <validator-indexes.tsv)" -eq 18
        ./vectors records >records.tsv
        test "$(wc -l <records.tsv)" -eq 4
        ./vectors redelegate >redelegate.tsv
        test "$(wc -l <redelegate.tsv)" -eq 6
        ./vectors queue-bounds >queue-bounds.tsv
        test "$(wc -l <queue-bounds.tsv)" -eq 18
        ./vectors queue-times >queue-times.tsv
        test "$(wc -l <queue-times.tsv)" -eq 54
        ./vectors authorization >authorization.tsv
        test "$(wc -l <authorization.tsv)" -eq 50
        ./vectors validator-queue >validator-queue.tsv
        test "$(wc -l <validator-queue.tsv)" -eq 30
        ./vectors issue >issuance.tsv
        test "$(wc -l <issuance.tsv)" -eq 70
        ./vectors >accounts.tsv
        ./vectors unbond >unbond.tsv
        ./vectors power >power.tsv
        ./vectors cancel >cancel.tsv
        ./vectors history >history.tsv
        test "$(wc -l <history.tsv)" -eq 9
        test "$(wc -l <cancel.tsv)" -eq 18
        test "$(wc -l <power.tsv)" -eq 126
        test "$(wc -l <unbond.tsv)" -eq 8
        test "$(wc -l <accounts.tsv)" -eq 80
    )
    echo "$version produced 43 creation checks, 28 validator edits, 62 description edits, 52 unjail cases, 63 slashing parameter cases, 24 rank decisions, 24 validator queue deletions, 24 vote windows, 16 signing records, 14 validator selections, 9 power traces, 18 entry completions, 54 redelegation slashes, 18 final-share cases, 50 unbonding slashes, 24 validator slashes, 8 validator removals, 10 validator completions, 22 commission cases, 10 unbonding limit cases, 28 self-delegation cases, 18 queue bounds, 32 pool decisions, 4 delegation traces, 9 prerequisite cases, 4 record traces, 6 redelegation cases, 48 time parses, 50 authorization cases, 30 validator queue cases, 70 share issues, 80 redemptions, 8 unbonding traces, 18 cancellations, 9 history traces and 126 power conversions"
done
for project in "${sdk_projects[@]}"; do
    case "$project" in
        gaia|osmosis|legacy) penalties=$project ;;
        *) penalties=celestia ;;
    esac
    cmp "$out/$project/downtime-penalties.tsv" "crates/slashing/tests/fixtures/downtime-penalty-$penalties.tsv"
    if [[ "$project" == osmosis ]]; then
        cmp "$out/$project/downtime.tsv" crates/slashing/tests/fixtures/downtime-osmosis.tsv
    else
        cmp "$out/$project/downtime.tsv" crates/slashing/tests/fixtures/downtime.tsv
    fi
    case "$project" in
        legacy) edit=edit-legacy ;;
        osmosis|gaia) edit=edit ;;
        v4|v5|v6) edit=edit-25 ;;
        v7|v8|v9|celestia) edit=edit-60 ;;
        *) exit 1 ;;
    esac
    cmp "$out/$project/edits.tsv" "crates/coins/tests/fixtures/$edit.tsv"
    cmp "$out/$project/creations.tsv" "crates/coins/tests/fixtures/create${edit#edit}.tsv"
    cmp "$out/$project/descriptions.tsv" crates/coins/tests/fixtures/descriptions.tsv
    head -n 50 "$out/$project/unjail.tsv" | cmp - crates/coins/tests/fixtures/unjail.tsv
    if [[ "$project" == legacy ]]; then
        tail -n 2 "$out/$project/unjail.tsv" | cmp - crates/coins/tests/fixtures/unjail-legacy.tsv
    else
        tail -n 2 "$out/$project/unjail.tsv" | cmp - crates/coins/tests/fixtures/unjail-missing.tsv
    fi
    cmp "$out/$project/slashing-params.tsv" crates/slashing/tests/fixtures/params.tsv
    if [[ "$project" != legacy ]]; then
        cmp "$out/$project/slashing-nil.tsv" crates/slashing/tests/fixtures/params-nil.tsv
    fi
    cmp "$out/$project/signing-info.tsv" crates/slashing/tests/fixtures/signing-info.tsv
    cmp "$out/$project/selection.tsv" crates/coins/tests/fixtures/validator-selection.tsv
    if [[ "$project" != gaia ]]; then
        cmp "$out/$project/ranked.tsv" "$out/osmosis/ranked.tsv"
        cmp "$out/$project/powers.tsv" "$out/osmosis/powers.tsv"
    fi
    cmp "$out/$project/last-share.tsv" "$out/osmosis/last-share.tsv"
    cmp "$out/$project/removals.tsv" "$out/osmosis/removals.tsv"
    if [[ $project != legacy ]]; then
        cmp "$out/$project/entries.tsv" "$out/osmosis/entries.tsv"
        cmp "$out/$project/redelegation-slashes.tsv" "$out/osmosis/redelegation-slashes.tsv"
        cmp "$out/$project/unbonding-slashes.tsv" "$out/osmosis/unbonding-slashes.tsv"
        cmp "$out/$project/charges.tsv" "$out/osmosis/charges.tsv"
        cmp "$out/$project/slashes.tsv" "$out/osmosis/slashes.tsv"
        cmp "$out/$project/dequeue.tsv" "$out/osmosis/dequeue.tsv"
        cmp "$out/$project/completions.tsv" "$out/osmosis/completions.tsv"
        cmp "$out/$project/commissions.tsv" "$out/osmosis/commissions.tsv"
    fi
    if [[ $project != legacy && $project != gaia ]]; then
        cmp "$out/$project/redelegate.tsv" "$out/osmosis/redelegate.tsv"
    fi
    if [[ $project != legacy ]]; then
        cmp "$out/$project/unbonding-limit.tsv" "$out/osmosis/unbonding-limit.tsv"
        cmp "$out/$project/delegations.tsv" "$out/osmosis/delegations.tsv"
        cmp "$out/$project/prerequisites.tsv" "$out/osmosis/prerequisites.tsv"
        cmp "$out/$project/authorization.tsv" "$out/osmosis/authorization.tsv"
        cmp "$out/$project/history.tsv" "$out/osmosis/history.tsv"
        cmp "$out/$project/unbond.tsv" "$out/osmosis/unbond.tsv"
    fi
    cmp "$out/$project/queue-bounds.tsv" "$out/osmosis/queue-bounds.tsv"
    cmp "$out/$project/queue-times.tsv" "$out/osmosis/queue-times.tsv"
    cmp "$out/$project/validator-queue.tsv" "$out/osmosis/validator-queue.tsv"
    cmp "$out/$project/cancel.tsv" "$out/osmosis/cancel.tsv"
    cmp "$out/$project/validator-indexes.tsv" "$out/osmosis/validator-indexes.tsv"
    cmp "$out/$project/records.tsv" "$out/osmosis/records.tsv"
    cmp "$out/$project/self-delegation.tsv" "$out/osmosis/self-delegation.tsv"
    cmp "$out/$project/pools.tsv" "$out/osmosis/pools.tsv"
    cmp "$out/$project/power.tsv" "$out/osmosis/power.tsv"
    cmp "$out/$project/issuance.tsv" "$out/osmosis/issuance.tsv"
    cmp "$out/$project/accounts.tsv" "$out/osmosis/accounts.tsv"
done
cmp "$out/osmosis/accounts.tsv" crates/coins/tests/fixtures/redemption.tsv
cmp "$out/osmosis/unbond.tsv" crates/store/tests/fixtures/unbonding.tsv
cmp "$out/legacy/unbond.tsv" crates/store/tests/fixtures/unbonding-legacy.tsv
cmp "$out/osmosis/power.tsv" crates/coins/tests/fixtures/power.tsv
cmp "$out/osmosis/cancel.tsv" crates/coins/tests/fixtures/cancellation.tsv
cmp "$out/osmosis/history.tsv" crates/store/tests/fixtures/history.tsv
cmp "$out/legacy/history.tsv" crates/store/tests/fixtures/history-legacy.tsv
cmp "$out/osmosis/issuance.tsv" crates/coins/tests/fixtures/issuance.tsv
cmp "$out/osmosis/validator-queue.tsv" crates/store/tests/fixtures/validator-queue.tsv
cmp "$out/osmosis/authorization.tsv" crates/coins/tests/fixtures/stake-authorization.tsv
cmp "$out/legacy/authorization.tsv" crates/coins/tests/fixtures/stake-authorization-legacy.tsv
cmp "$out/osmosis/queue-times.tsv" crates/store/tests/fixtures/queue-times.tsv
cmp "$out/osmosis/redelegate.tsv" crates/store/tests/fixtures/redelegate.tsv
cmp "$out/gaia/redelegate.tsv" crates/store/tests/fixtures/redelegate-gaia.tsv
cmp "$out/legacy/redelegate.tsv" crates/store/tests/fixtures/redelegate-legacy.tsv
cmp "$out/osmosis/validator-indexes.tsv" crates/store/tests/fixtures/validator-indexes.tsv
cmp "$out/osmosis/records.tsv" crates/store/tests/fixtures/staking-records.tsv
cmp "$out/osmosis/prerequisites.tsv" crates/store/tests/fixtures/redelegation-checks.tsv
cmp "$out/legacy/prerequisites.tsv" crates/store/tests/fixtures/redelegation-checks-legacy.tsv
cmp "$out/osmosis/delegations.tsv" crates/store/tests/fixtures/delegations.tsv
cmp "$out/legacy/delegations.tsv" crates/store/tests/fixtures/delegations-legacy.tsv
cmp "$out/osmosis/pools.tsv" crates/coins/tests/fixtures/delegation-pools.tsv
cmp "$out/osmosis/queue-bounds.tsv" crates/store/tests/fixtures/queue-bounds.tsv
cmp "$out/osmosis/last-share.tsv" crates/coins/tests/fixtures/last-share.tsv
cmp "$out/osmosis/self-delegation.tsv" crates/coins/tests/fixtures/self-delegation.tsv
cmp "$out/osmosis/unbonding-limit.tsv" crates/store/tests/fixtures/unbonding-limit.tsv
cmp "$out/legacy/unbonding-limit.tsv" crates/store/tests/fixtures/unbonding-limit-legacy.tsv
cmp "$out/osmosis/commissions.tsv" crates/coins/tests/fixtures/staking-commission.tsv
cmp "$out/legacy/commissions.tsv" crates/coins/tests/fixtures/staking-commission-legacy.tsv
cmp "$out/commission-caps.tsv" crates/coins/tests/fixtures/commission-caps.tsv
cmp "$out/osmosis/dequeue.tsv" crates/coins/tests/fixtures/dequeue.tsv
cmp "$out/legacy/dequeue.tsv" crates/coins/tests/fixtures/dequeue-legacy.tsv
cmp "$out/osmosis/completions.tsv" crates/coins/tests/fixtures/validator-completion.tsv
cmp "$out/osmosis/removals.tsv" crates/coins/tests/fixtures/validator-removal.tsv
cmp "$out/legacy/completions.tsv" crates/coins/tests/fixtures/validator-completion-legacy.tsv
cmp "$out/osmosis/charges.tsv" crates/coins/tests/fixtures/slash-charge.tsv
cmp "$out/legacy/charges.tsv" crates/coins/tests/fixtures/slash-charge-legacy.tsv
cmp "$out/osmosis/slashes.tsv" crates/coins/tests/fixtures/validator-slash.tsv
cmp "$out/legacy/slashes.tsv" crates/coins/tests/fixtures/validator-slash-legacy.tsv
cmp "$out/osmosis/unbonding-slashes.tsv" crates/coins/tests/fixtures/unbonding-slash.tsv
cmp "$out/legacy/unbonding-slashes.tsv" crates/coins/tests/fixtures/unbonding-slash-legacy.tsv
cmp "$out/osmosis/redelegation-slashes.tsv" crates/coins/tests/fixtures/redelegation-slash.tsv
cmp "$out/legacy/redelegation-slashes.tsv" crates/coins/tests/fixtures/redelegation-slash-legacy.tsv
cmp "$out/osmosis/entries.tsv" crates/store/tests/fixtures/entries.tsv
cmp "$out/legacy/entries.tsv" crates/store/tests/fixtures/entries-legacy.tsv
cmp "$out/osmosis/powers.tsv" crates/coins/tests/fixtures/validator-powers.tsv
cmp "$out/gaia/powers.tsv" crates/coins/tests/fixtures/validator-powers-v053.tsv

cmp "$out/osmosis/ranked.tsv" crates/coins/tests/fixtures/ranked.tsv
cmp "$out/gaia/ranked.tsv" crates/coins/tests/fixtures/ranked-v053.tsv
