#!/usr/bin/env bash
# Pass the Celestia conformance directory and the Osmosis and Gaia Go modules.
set -euo pipefail
root="$PWD"
source "$root/conformance/sdk-module.sh"
mkdir -p target/distribution-vectors
lookup=target/distribution-vectors/withdrawal-lookup.tsv
: >"$lookup"
schedule=target/distribution-vectors/schedule.tsv
: >"$schedule"
for project in "${sdk_projects[@]}"; do
    work="$root/target/distribution-vectors/$project"
    sdk_module "$project" "$work" "$@"
    cp "$root/conformance/distribution/main.go" "$root/conformance/distribution/accrual.go" "$work/"
    cp "$root/conformance/distribution/$keeper" "$work/"
    cp "$root/conformance/distribution/${keeper%keeper.go}payout.go" "$root/conformance/distribution/${keeper%keeper.go}schedule.go" "$work/"
    (
        cd "$work"
        go run -p 3 -mod=readonly main.go keeper.go payout.go accrual.go schedule.go >keeper.tsv
        head -n 25 keeper.tsv >periods.tsv
        sed -n '26,30p' keeper.tsv >references.tsv
        sed -n '31,42p' keeper.tsv >payouts.tsv
        sed -n '43,52p' keeper.tsv >commissions.tsv
        sed -n '53,54p' keeper.tsv >lookup.tsv
        sed -n '55,75p' keeper.tsv >accruals.tsv
        sed -n '76,79p' keeper.tsv >empty.tsv
        sed -n '80,85p' keeper.tsv >schedule.tsv
        sed -n '86,101p' keeper.tsv >voters.tsv
        sed -n '102,121p' keeper.tsv >removals.tsv
        sed -n '122,124p' keeper.tsv >initial.tsv
        sed -n '125,134p' keeper.tsv >slash.tsv
        tail -n +135 keeper.tsv >starts.tsv
        test "$(wc -l <starts.tsv)" -eq 10
        test "$(wc -l <slash.tsv)" -eq 10
        test "$(wc -l <initial.tsv)" -eq 3
        test "$(wc -l <removals.tsv)" -eq 20
        test "$(wc -l <voters.tsv)" -eq 16
        test "$(wc -l <schedule.tsv)" -eq 6
        test "$(wc -l <empty.tsv)" -eq 4
        test "$(wc -l <accruals.tsv)" -eq 21
        test "$(wc -l <lookup.tsv)" -eq 2
        test "$(wc -l <commissions.tsv)" -eq 10
        test "$(wc -l <payouts.tsv)" -eq 12
        test "$(wc -l <references.tsv)" -eq 5
    )
    test "$(wc -l <"$work/periods.tsv")" -eq 25
    cmp "$root/crates/coins/tests/fixtures/commissions.tsv" "$work/commissions.tsv"
    awk -v mod="$version" '{ print mod "\t" $0 }' "$work/lookup.tsv" >>"$lookup"
    cmp "$work/accruals.tsv" crates/coins/tests/fixtures/accruals.tsv
    cmp "$work/empty.tsv" crates/coins/tests/fixtures/empty-validator.tsv
    awk -v mod="$version" '{ print mod "\t" $0 }' "$work/schedule.tsv" >>"$schedule"
    cmp "$work/initial.tsv" crates/store/tests/fixtures/initial-rewards.tsv
    cmp "$work/voters.tsv" crates/coins/tests/fixtures/voters.tsv
    echo "$version produced 10 delegation starts, 10 slash hook traces, 3 validator creation traces, 20 validator removals, 16 voter allocations, 6 allocation heights, 4 empty validator cases, 25 period changes, 5 reference changes, 12 withdrawals, 10 commission cases, 2 stake lookups and 21 delegation calculations"
done
cmp "$lookup" crates/coins/tests/fixtures/withdrawal-lookup.tsv
cmp "$schedule" crates/coins/tests/fixtures/schedule.tsv
v=target/distribution-vectors
# Check the payout and ordered cleanup from AfterValidatorRemoved.
for project in legacy v4 v5 v6 v7 v8 v9 celestia; do
    cmp "$v/$project/removals.tsv" "$v/osmosis/removals.tsv"
done
paste "$v/osmosis/removals.tsv" "$v/gaia/removals.tsv" |
    awk -F '\t' '
    BEGIN { OFS="\t" }
    NF!=12 || $1!=$7 || $2!=$8 || $3!=$9 { exit 1 }
    { print $1,$2,$3,$4,$5,$6,$10,$11,$12 }' >"$v/removals.tsv"
cmp "$v/removals.tsv" crates/coins/tests/fixtures/removals.tsv

for project in legacy v4 v5 v6 v7 v8 v9; do
    cmp "$v/$project/periods.tsv" "$v/osmosis/periods.tsv"
done
# Share inputs, ratios and period numbers. Only the failure mode and
# ordered writes differ across the three groups of SDK releases.
paste "$v/osmosis/periods.tsv" "$v/celestia/periods.tsv" "$v/gaia/periods.tsv" |
    awk -F '\t' '
    BEGIN { OFS="\t" }
    NF!=27 { exit 1 }
    {
        for (i=1; i<=9; i++) {
            if (i==6 || i==7) continue
            if ($i!=$(i+9) || $i!=$(i+18)) exit 1
        }
        print $1,$2,$3,$4,$5,$6,$7,$15,$16,$24,$25,$8,$9
    }' >"$v/periods.tsv"
cmp "$v/periods.tsv" crates/coins/tests/fixtures/periods.tsv
for project in legacy v4 v5 v6 v7 v8 v9 celestia; do
    cmp "$v/$project/references.tsv" "$v/osmosis/references.tsv"
done
paste "$v/osmosis/references.tsv" "$v/gaia/references.tsv" |
    awk -F '\t' 'BEGIN { OFS="\t" } NF!=6 || $1!=$4 { exit 1 } { print $1,$2,($3=="" ? "-" : $3),$5,($6=="" ? "-" : $6) }' >"$v/references.tsv"
cmp "$v/references.tsv" crates/coins/tests/fixtures/references.tsv

# The public response and decimal amounts agree. Modern Celestia defers
# hook transfers. Gaia credits nonempty change before debiting outstanding.
for project in v4 v5 v6 v7 v8 v9; do
    cmp "$v/$project/payouts.tsv" "$v/celestia/payouts.tsv"
done
cmp "$v/legacy/payouts.tsv" "$v/osmosis/payouts.tsv"
paste "$v/osmosis/payouts.tsv" "$v/celestia/payouts.tsv" "$v/gaia/payouts.tsv" |
    awk -F '\t' '
    BEGIN { OFS="\t" }
    NF!=33 { exit 1 }
    {
        for (i=1; i<=10; i++) {
            if (i==8) continue
            if ($i!=$(i+11) || $i!=$(i+22)) exit 1
        }
        print $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$19,$22,$30,$33
    }' >"$v/payouts.tsv"
cmp "$v/payouts.tsv" crates/coins/tests/fixtures/payouts.tsv

# All keepers agree when the historical reference is retained. The legacy
# keeper can only fail by panic and Gaia propagates retention errors.
for project in celestia v4 v5 v6 v7 v8 v9; do
    cmp "$v/$project/slash.tsv" "$v/osmosis/slash.tsv"
done
cmp "$v/legacy/slash.tsv" "$v/gaia/slash.tsv"
paste "$v/osmosis/slash.tsv" "$v/gaia/slash.tsv" |
    awk -F '\t' 'BEGIN { OFS="\t" }
        NF!=12 || $1!=$7 || $2!=$8 || $3!=$9 { exit 1 }
        { print $1,$2,$3,$4,$5,$6,$10,$11,$12 }' >"$v/slash-events.tsv"
cmp "$v/slash-events.tsv" crates/coins/tests/fixtures/slash-events.tsv

for project in legacy v4 v5 v6 v7 v8 v9 celestia gaia; do
    cmp "$v/$project/starts.tsv" "$v/osmosis/starts.tsv"
done
cmp "$v/osmosis/starts.tsv" crates/coins/tests/fixtures/delegation-starts.tsv
