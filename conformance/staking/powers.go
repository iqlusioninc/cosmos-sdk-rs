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
	removed  []string
	movement string
	staking.BankKeeper
	active bool
	data   map[string][]byte
	writes []string
	total  string
}

func (m memory) ranked(start, end []byte, reverse bool) *powers {
	if m.power == nil && m.slashWrites == nil {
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

func (t *powerTrace) SendCoinsFromModuleToModule(_ bankContext, from, to string, coins sdk.Coins) error {
	if t.movement != "" || len(coins) != 1 {
		panic("unexpected movement")
	}
	t.movement = from + ">" + to + ":" + coins[0].Amount.String()
	return nil
}

// Exercise the keeper's end block with changing membership. Operators
// have distinct suffixes in the token amount, including sub-power dust.
func validatorSelection() {
	for _, tc := range []struct {
		max                uint32
		prior, power, dust [4]int64
	}{
		{2, [4]int64{8, 6}, [4]int64{8, 6, 7, 1}, [4]int64{1, 2, 3, 4}},
		{2, [4]int64{8, 6}, [4]int64{8, 6, 7, 1}, [4]int64{1, 2, 2, 4}},
		{2, [4]int64{8, 6}, [4]int64{4, 6, 7, 9}, [4]int64{1, 2, 3, 4}},
		{2, [4]int64{8, 6}, [4]int64{4, 6, 7, 9}, [4]int64{}},
		{2, [4]int64{0, 0, 9, 8}, [4]int64{2, 2, 2, 2}, [4]int64{9, 8, 8, 9}},
		{2, [4]int64{0, 0, 9, 8}, [4]int64{2, 2, 2, 2}, [4]int64{1, 2, 3, 4}},
		{1, [4]int64{6, 7, 9, 8}, [4]int64{6, 7, 9, 8}, [4]int64{1, 2, 3, 4}},
		{3, [4]int64{6, 7, 9}, [4]int64{0, 7, 0, 0}, [4]int64{1, 2, 3, 4}},
		{4, [4]int64{6, 7, 9, 8}, [4]int64{}, [4]int64{1, 2, 3, 4}},
		{4, [4]int64{}, [4]int64{0, 4, 0, 4}, [4]int64{1, 2, 3, 4}},
		{4, [4]int64{}, [4]int64{}, [4]int64{1, 2, 3, 4}},
		{2, [4]int64{6, 7}, [4]int64{6, 7, 6, 6}, [4]int64{1, 2, 3, 4}},
		{2, [4]int64{6, 7}, [4]int64{7, 6, 0, 0}, [4]int64{1, 2, 3, 4}},
		{3, [4]int64{6, 7}, [4]int64{6, 7, 5, 5}, [4]int64{1, 2, 3, 4}},
	} {
		trace := &powerTrace{total: "-"}
		k, ctx := measuredKeeper(trace, nil, nil)
		cfg := staking.DefaultParams()
		cfg.MaxValidators = tc.max
		k.SetParams(ctx, cfg)
		var previous, current []string
		for i, n := range tc.power {
			op := sdk.ValAddress(bytes.Repeat([]byte{byte(i + 1)}, 20))
			phase := staking.Bonded
			prior := tc.prior[i]
			if prior == 0 {
				phase = staking.Unbonded
				prior = -1
			}
			v := makeValidator(op, phase)
			v.Tokens = k.PowerReduction(ctx).MulRaw(n).Add(number(tc.dust[i]))
			seedPower(k, ctx, v, op, prior)
			previous = append(previous, fmt.Sprint(tc.prior[i]))
			current = append(current, v.Tokens.String())
		}
		trace.active = true
		updates, err := k.ApplyAndReturnValidatorSetUpdates(ctx)
		must(err)
		var powers []string
		for _, u := range updates {
			powers = append(powers, fmt.Sprint(u.Power))
		}
		if len(powers) != len(trace.writes)+len(trace.removed) {
			panic("unexpected validator update count")
		}
		fields := []string{fmt.Sprint(tc.max), strings.Join(previous, ","), strings.Join(current, ","), strings.Join(trace.writes, ","), strings.Join(trace.removed, ","), strings.Join(powers, ","), trace.movement, trace.total}
		for i, f := range fields {
			if f == "" {
				fields[i] = "-"
			}
		}
		fmt.Println(strings.Join(fields, "\t"))
	}
}

// Isolate the power-index decision in ApplyAndReturnValidatorSetUpdates.
// With no previous power, a nonzero selection always emits one update.
// A bank transfer distinguishes a new bond from a retained validator.
func rankedOperators() {
	for phase := staking.BondStatus(0); phase <= staking.Bonded; phase++ {
		for _, jailed := range []bool{false, true} {
			for _, tokens := range []int64{999999, 1000000, 2000001} {
				result := rankedOperator(phase, jailed, tokens)
				fmt.Printf("%d\t%t\t%d\t%s\n", phase, jailed, tokens, result)
			}
		}
	}
}

func rankedOperator(phase staking.BondStatus, jailed bool, tokens int64) (out string) {
	trace := &powerTrace{total: "-"}
	k, ctx := measuredKeeper(trace, nil, nil)
	op := sdk.ValAddress(bytes.Repeat([]byte{1}, 20))
	v := makeValidator(op, phase)
	v.Tokens = number(tokens)
	seedPower(k, ctx, v, op, -1)
	if jailed {
		// Keep the rank entry to exercise the keeper's consistency check.
		v.Jailed = true
		k.SetValidator(ctx, v)
	}
	trace.active = true
	defer func() {
		if r := recover(); r != nil {
			out = fmt.Sprintf("panic:%v", r)
		}
	}()
	updates, err := k.ApplyAndReturnValidatorSetUpdates(ctx)
	if err != nil {
		return "error:" + err.Error()
	}
	if len(updates) == 0 {
		return "stop"
	}
	if len(updates) != 1 {
		panic("unexpected validator count")
	}
	action := "retain"
	if trace.movement != "" {
		action = "bond"
	}
	return fmt.Sprintf("%s:%d", action, updates[0].Power)
}
