// Run IncrementValidatorPeriod against each application's actual Go keeper.
// The first write to a historical record releases the old reference. On an
// arithmetic failure its presence distinguishes the order of the two steps.
package main

import (
	"errors"
	"fmt"
	"math/big"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
)

type accounts struct{ distr.AccountKeeper }

func (accounts) GetModuleAddress(string) sdk.AccAddress { return make([]byte, 20) }

type trace struct {
	fail              string
	historyWrites     int
	storeWrites       []string
	data              map[string][]byte
	writes            []string
	reads             []string
	periods           []string
	pool, outstanding string
}

func (t *trace) get(key []byte) []byte {
	t.recordPeriod(key)
	t.reads = append(t.reads, fmt.Sprintf("%02x", key[0]))
	return t.data[string(key)]
}
func (t *trace) set(key, value []byte) {
	t.data[string(key)] = value
	t.storeWrites = append(t.storeWrites, fmt.Sprintf("%x=%x", key, value))
	t.writes = append(t.writes, fmt.Sprintf("set%02x", key[0]))
}
func (t *trace) remove(key []byte) {
	delete(t.data, string(key))
	t.writes = append(t.writes, fmt.Sprintf("del%02x", key[0]))
}

type example struct {
	rewards, prior string
	tokens         int64
	period         uint64
	refs           uint32
	acquire        bool
	start          *startCase
}

func run(c example) {
	t := &trace{data: make(map[string][]byte)}
	increment := prepare(t, c)
	t.writes = nil
	outcome := "ok"
	var ratio string
	var next uint64
	defer func() {
		if r := recover(); r != nil {
			if !strings.Contains(fmt.Sprint(r), "overflow") && !(c.refs == 0 && fmt.Sprint(r) == "cannot set negative reference count") {
				panic(r)
			}
			outcome = "panic"
		}
		fmt.Printf("%s\t%s\t%d\t%d\t%d\t%s\t%s\t%s\t%d\n",
			c.prior, c.rewards, c.tokens, c.period, c.refs, outcome, strings.Join(t.writes, ","), ratio, next)
	}()
	var err error
	ratio, next, err = increment()
	if err != nil {
		if c.refs == 0 && strings.Contains(err.Error(), "no historical rewards for validator") {
			outcome = "missing"
			return
		}
		if !strings.Contains(err.Error(), "reward ratio overflow") {
			panic(err)
		}
		outcome = "error"
	}
}

// A real AfterDelegationModified acquires the reference before writing
// delegator starting info. Record both the new count and the ordered writes.
func acquire(refs uint32) {
	t := &trace{data: make(map[string][]byte)}
	run := prepare(t, example{rewards: "1", prior: "2", tokens: 1, period: 9, refs: refs, acquire: true})
	t.writes = nil
	defer func() {
		if r := recover(); r != nil {
			if fmt.Sprint(r) != "reference count should never exceed 2" {
				panic(r)
			}
			fmt.Printf("%d\tpanic\t%s\n", refs, strings.Join(t.writes, ","))
		}
	}()
	_, next, err := run()
	if err != nil {
		panic(err)
	}
	fmt.Printf("%d\t%d\t%s\n", refs, next, strings.Join(t.writes, ","))
}

// An empty validator diverts current rewards to the fee pool. Keep a
// non-zero initial balance on each side to distinguish addition from set.
func runEmptyValidators() {
	for _, rewards := range []string{"", "0.000000000000000001", "1.875", "9.875"} {
		t := &trace{data: make(map[string][]byte)}
		change := prepare(t, example{rewards: rewards, prior: "2.25", tokens: 0, period: 9, refs: 2})
		t.writes = nil
		ratio, next, err := change()
		check(err)
		fmt.Printf("%s\t%s\t%s\t%s\t%d\t%s\n", rewards, t.pool, t.outstanding, ratio, next, strings.Join(t.writes, ","))
	}
}

func main() {
	// An absent historical key differs from an encoded zero record.
	run(example{rewards: "1", prior: "0", tokens: 1, period: 9, refs: 0})
	large := new(big.Int).Lsh(big.NewInt(1), 255).String()
	for _, period := range []uint64{0, 9, ^uint64(0)} {
		for _, refs := range []uint32{1, 2} {
			for _, v := range []example{
				{rewards: "1", prior: "2", tokens: 3},
				{rewards: "0.000000000000000001", prior: "0.1", tokens: 10},
				{rewards: "1.100000000000000009", prior: "0.7", tokens: 2},
				{rewards: large, prior: large, tokens: 1},
			} {
				v.period, v.refs = period, refs
				run(v)
			}
		}
	}
	for _, refs := range []uint32{0, 1, 2, 3, ^uint32(0)} {
		acquire(refs)
	}
	runPayouts()
	runCommissions()
	for _, present := range []bool{false, true} {
		t := &trace{data: make(map[string][]byte)}
		err := missingStake(t, present)
		var code interface {
			Codespace() string
			ABCICode() uint32
		}
		if !errors.As(err, &code) || len(t.writes) != 0 {
			panic(fmt.Sprintf("unexpected withdrawal result: %v %v", err, t.writes))
		}
		fmt.Printf("%t\t%s\t%d\t%s\n", present, code.Codespace(), code.ABCICode(), strings.Join(t.reads, ","))
	}
	runAccruals()
	runEmptyValidators()
	runSchedule()
	runVoters()
	runRemovals()
	for _, length := range []int{1, 20, 32} {
		op := make(sdk.ValAddress, length)
		for i := range op {
			op[i] = byte(i + 1)
		}
		t := createValidator(op)
		if len(t.reads) != 0 || len(t.storeWrites) != 4 || len(t.writes) != 4 {
			panic("unexpected validator creation trace")
		}
		fmt.Printf("%x\t%s\n", []byte(op), strings.Join(t.storeWrites, ","))
	}
	runSlashes()
	runStarts()
}

// AfterDelegationModified stores the truncated token value. Capture
// real keeper output, including Go's unsigned period and height casts.
type startCase struct {
	height        int64
	period        uint64
	tokens        int64
	total, shares string
}

func runStarts() {
	for _, c := range []startCase{
		{0, 1, 10, "10", "1"},
		{23, 9, 2, "3", "1"},
		{42, 2, 7, "3", "2"},
		{41, 0, 10, "11", "1.111111111111111111"},
		{-1, 1, 1, "2", "0.000000000000000001"},
		{17777777, 1 << 40, 91234567891234, "151.125000000000000001", "100.987654321"},
		{123, ^uint64(0), 100, "100", "100"},
		{1 << 47, 11, 0, "38", "13"},
		{421, 20, 31, "0.000000000000000017", "0.000000000000000013"},
		{11, 42, 1, "7.31", "0"},
	} {
		t := &trace{data: make(map[string][]byte)}
		run := prepare(t, example{rewards: "1", prior: "2", tokens: c.tokens, period: c.period, refs: 1, acquire: true, start: &c})
		t.storeWrites = nil
		_, refs, err := run()
		if err != nil || refs != 2 || len(t.storeWrites) != 2 {
			panic(fmt.Sprintf("unexpected delegator initialization %v %d %v", err, refs, t.storeWrites))
		}
		_, raw, ok := strings.Cut(t.storeWrites[1], "=")
		if !ok {
			panic("missing starting information")
		}
		fmt.Printf("%d\t%d\t%d\t%s\t%s\t%s\n", c.height, c.period, c.tokens, c.total, c.shares, raw)
	}
}

// A validator with one token and one delegator makes the period
// increase exactly the amount left after commission. Record real SDK
// withdrawals through the public keeper and the staking hook.
type payoutCase struct {
	amount, rate, cap string
	hook              bool
}

type payout struct {
	commission, shared, paid, sent, remaining, pool string
	writes                                          []string
}

func check(err error) {
	if err != nil {
		panic(err)
	}
}

func field(s string) string {
	if s == "" {
		return "-"
	}
	return s
}

func runPayouts() {
	check(sdk.RegisterDenom("uatom", coins("0.000001")[0].Amount))
	for _, c := range []payoutCase{
		{amount: "12.5", rate: "0.2"},
		{amount: "1.999999999999999999", rate: "0.1"},
		{amount: "0.000000000000000025", rate: "0.1"},
		{amount: "0.000000000000000035", rate: "0.1"},
		{amount: "17.99", rate: "1"},
		{amount: "7.75", rate: "0", cap: "5.125"},
	} {
		for _, hook := range []bool{false, true} {
			c.hook = hook
			r := withdraw(c)
			fmt.Printf("%s\t%s\t%s\t%t\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n", c.amount, c.rate, field(c.cap), hook,
				field(r.commission), field(r.shared), field(r.paid), field(r.sent), field(r.remaining), field(r.pool), strings.Join(r.writes, ","))
		}
	}
}

// Exercise the public validator path independently of delegator rewards.
// A fraction remains commission and outstanding until a later withdrawal.
func forCommissions(apply func(sdk.DecCoins, sdk.DecCoins)) {
	for _, test := range [][2]string{
		{"", ""}, {"0", ""}, {"0.000000000000000001", ""},
		{"0.999999999999999999", ""}, {"1", ""}, {"1.000000000000000001", ""},
		{"7.75", "2.125"}, {"0.125", "1.5"}, {"10", "2"},
		{"9007199254740993.999999999999999999", "0.000000000000000001"},
	} {
		var earned sdk.DecCoins
		for i, amount := range test {
			if amount != "" {
				v := coins(amount)[0]
				v.Denom = []string{"uatom", "uosmo"}[i]
				earned = append(earned, v)
			}
		}
		outstanding := earned.Add(coins("3.5")[0])
		apply(earned, outstanding)
	}
}

func runCommissions() {
	forCommissions(func(earned, outstanding sdk.DecCoins) {
		result := withdrawCommission(earned, outstanding)
		fmt.Printf("%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n",
			field(earned.String()), field(outstanding.String()), result.status,
			field(result.paid), field(result.sent), field(result.kept), field(result.left),
			field(strings.Join(result.writes, ",")))
	})
}

// Exercise the actual distribution hooks, including the case where the
// operator and its default withdrawal address are both blocked.
func runRemovals() {
	forCommissions(func(earned, outstanding sdk.DecCoins) {
		for _, blocked := range []bool{false, true} {
			result := removeValidator(earned, outstanding, blocked)
			fmt.Printf("%s\t%s\t%t\t%s\t%s\t%s\n",
				field(earned.String()), field(outstanding.String()), blocked,
				field(result.sent), field(result.pool), strings.Join(result.writes, ","))
		}
	})
}

type commissionResult struct {
	status, paid, sent, kept, left string
	writes                         []string
}

func commissionStatus(err error) string {
	if err == nil {
		return "ok"
	}
	if !errors.Is(err, distr.ErrNoValidatorCommission) {
		panic(err)
	}
	return "empty"
}

// All releases use the same fee pool after reserving any proposer reward.
// Set that reward to zero here so the ordered voter pass is comparable.
func runVoters() {
	for _, tax := range []string{"0", "0.02", "0.333333333333333333", "1"} {
		for _, powers := range [][]int64{{7}, {1, 2, 4}, {14, 0, 11}, {2, 3, 5, 7}} {
			var total int64
			var inputs []string
			for _, power := range powers {
				total += power
				inputs = append(inputs, fmt.Sprint(power))
			}
			rewards, community := voterRewards(tax, total, powers)
			fmt.Printf("%s\t%s\t%s\t%s\n", tax, strings.Join(inputs, ","), strings.Join(rewards, ","), community)
		}
	}
}

func voterAddress(index int) sdk.ValAddress {
	op := make(sdk.ValAddress, 20)
	op[0] = byte(1 + index)
	return op
}

// Only these tests inject a write error. The first history write closes
// the period. The second retains the period for the slash event.
func (t *trace) failWrite(key []byte) error {
	if t.fail == "" {
		return nil
	}
	var stage string
	switch key[0] {
	case distr.ValidatorHistoricalRewardsPrefix[0]:
		t.historyWrites++
		if t.historyWrites == 1 {
			stage = "close"
		} else {
			stage = "retain"
		}
	case distr.ValidatorSlashEventPrefix[0]:
		stage = "event"
	}
	if stage == "retain" && t.fail == "panic" {
		panic("retention panic")
	}
	if t.fail == stage {
		return errors.New("write " + stage)
	}
	return nil
}

func runSlashes() {
	for _, example := range []struct {
		height            int64
		fraction, failure string
	}{
		{17, "0", ""}, {17, "0.125", ""}, {-1, "0.000000000000000001", ""}, {17, "1", ""},
		{17, "-0.000000000000000001", ""}, {17, "1.000000000000000001", ""},
		{17, "0.25", "close"}, {17, "0.25", "retain"}, {17, "0.25", "panic"}, {17, "0.25", "event"},
	} {
		t := &trace{data: make(map[string][]byte)}
		op := voterAddress(0)
		apply := prepareSlash(t, op, example.height, example.fraction)
		t.fail = example.failure
		t.writes = nil
		status := "ok"
		func() {
			defer func() {
				if r := recover(); r != nil {
					msg := fmt.Sprint(r)
					switch {
					case strings.HasPrefix(msg, "fraction must be >=0 and <=1, current fraction: "):
						status = "invalid"
					case msg == "retention panic":
						status = "panic"
					case example.failure != "" && msg == "write "+example.failure:
						status = "error"
					default:
						panic(r)
					}
				}
			}()
			if err := apply(); err != nil {
				if example.failure == "" || !strings.Contains(err.Error(), "write "+example.failure) {
					panic(err)
				}
				status = "error"
			}
		}()
		event := t.data[string(distr.GetValidatorSlashEventKey(op, uint64(example.height), 1))]
		if (status == "ok") != (len(event) > 0) {
			panic("unexpected slash event")
		}
		fmt.Printf("%d\t%s\t%s\t%s\t%s\tx%x\n", example.height, example.fraction, example.failure, status, strings.Join(t.writes, ","), event)
	}
}
