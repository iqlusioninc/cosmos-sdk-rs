package main

import (
	"bytes"
	"fmt"
	"sort"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type powerTrace struct {
	staking.BankKeeper
	active bool
	data   map[string][]byte
	writes []string
	total  string
}

func (m memory) ranked(start, end []byte, reverse bool) *powers {
	if m.power == nil {
		panic("unexpected power iterator")
	}
	it := &powers{values: m.data}
	for key := range m.data {
		k := []byte(key)
		if bytes.Compare(k, start) >= 0 && (end == nil || bytes.Compare(k, end) < 0) {
			it.keys = append(it.keys, k)
		}
	}
	sort.Slice(it.keys, func(i, j int) bool {
		if reverse {
			return bytes.Compare(it.keys[i], it.keys[j]) > 0
		}
		return bytes.Compare(it.keys[i], it.keys[j]) < 0
	})
	return it
}

// Exercise ApplyAndReturnValidatorSetUpdates with a stable bonded set.
// Include a net-zero power change, ties and the raw previous-value check.
func votingPowers() {
	for _, tc := range []struct {
		old, current [3]int64
		noncanonical bool
	}{
		{[3]int64{7, 9, 3}, [3]int64{7, 9, 3}, false},
		{[3]int64{7, 9, 3}, [3]int64{8, 8, 3}, false},
		{[3]int64{7, 9, 3}, [3]int64{7, 9, 8}, false},
		{[3]int64{7, 9, 3}, [3]int64{7, 2, 3}, false},
		{[3]int64{7, 9, 3}, [3]int64{8, 512, 32}, false},
		{[3]int64{7, 9, 3}, [3]int64{1, 1, 1}, false},
		{[3]int64{-1, 9, 3}, [3]int64{7, 9, 3}, false},
		{[3]int64{-1, -1, -1}, [3]int64{129, 128, 127}, false},
		{[3]int64{7, 9, 3}, [3]int64{7, 9, 3}, true},
	} {
		trace := &powerTrace{total: "-"}
		k, ctx := measuredKeeper(trace, nil, nil)
		var previous, current []string
		for i, n := range tc.current {
			op := sdk.ValAddress(bytes.Repeat([]byte{byte(i + 1)}, 20))
			v := makeValidator(op, staking.Bonded)
			v.Tokens = k.PowerReduction(ctx).MulRaw(n)
			seedPower(k, ctx, v, op, tc.old[i])
			key := string(staking.GetLastValidatorPowerKey(op))
			if tc.noncanonical && i == 1 {
				trace.data[key] = append(trace.data[key], 0x10, 1)
			}
			encoded, ok := trace.data[key]
			last := "-"
			if ok {
				last = fmt.Sprintf("%x", encoded)
			}
			previous = append(previous, last)
			current = append(current, fmt.Sprint(n))
		}
		trace.active = true
		updates, err := k.ApplyAndReturnValidatorSetUpdates(ctx)
		must(err)
		var powers []string
		for _, update := range updates {
			powers = append(powers, fmt.Sprint(update.Power))
		}
		if len(powers) != len(trace.writes) {
			panic("unexpected update count")
		}
		fmt.Printf("%s\t%s\t%s\t%s\t%s\n", strings.Join(previous, ","), strings.Join(current, ","), strings.Join(trace.writes, ","), strings.Join(powers, ","), trace.total)
	}
}
