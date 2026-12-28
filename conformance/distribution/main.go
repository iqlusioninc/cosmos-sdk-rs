// Run IncrementValidatorPeriod against each application's actual Go keeper.
// The first write to a historical record releases the old reference. On an
// arithmetic failure its presence distinguishes the order of the two steps.
package main

import (
	"fmt"
	"math/big"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
)

type accounts struct{ distr.AccountKeeper }

func (accounts) GetModuleAddress(string) sdk.AccAddress { return make([]byte, 20) }

type trace struct {
	data   map[string][]byte
	writes []string
}

func (t *trace) get(key []byte) []byte { return t.data[string(key)] }
func (t *trace) set(key, value []byte) {
	t.data[string(key)] = value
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
}
