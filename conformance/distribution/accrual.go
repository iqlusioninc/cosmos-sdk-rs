// Execute CalculateDelegationRewards against the same recorded store
// as withdrawals. Use the SDK's own slash keys, encodings and iterator bounds.
package main

import (
	"encoding/binary"
	"fmt"
	"sort"
	"strings"
)

type events struct {
	start, end []byte
	data       map[string][]byte
	keys       []string
}

func (t *trace) events(start, end []byte) *events {
	e := &events{start: start, end: end, data: t.data}
	for k := range t.data {
		if k >= string(start) && (end == nil || k < string(end)) {
			e.keys = append(e.keys, k)
		}
	}
	sort.Strings(e.keys)
	return e
}

func (e *events) Domain() ([]byte, []byte) { return e.start, e.end }
func (e *events) Valid() bool              { return len(e.keys) > 0 }
func (e *events) Next()                    { e.keys = e.keys[1:] }
func (e *events) Key() []byte              { return []byte(e.keys[0]) }
func (e *events) Value() []byte            { return e.data[e.keys[0]] }
func (e *events) Error() error             { return nil }
func (e *events) Close() error             { return nil }

func (t *trace) recordPeriod(key []byte) {
	if t.periods != nil && key[0] == 5 {
		n := binary.LittleEndian.Uint64(key[len(key)-8:])
		t.periods = append(t.periods, fmt.Sprint(n))
	}
}

// Ratios are indexed by period starting at 2. Slashes are presented in
// height order including events in the delegation's starting period.
var ratios = []string{"0.25", "0.333333333333333333", "0.999999999999999999", "1.01", "3.141592653589793238"}

type accrual struct {
	stake, current, periods, fraction string
}

func runAccrual(c accrual) (reward string) {
	t := &trace{data: make(map[string][]byte)}
	defer func() {
		if failure := recover(); failure != nil {
			if !strings.HasPrefix(fmt.Sprint(failure), "calculated final stake for delegator ") {
				panic(failure)
			}
			reward = "mismatch"
		}
		fmt.Printf("%s\t%s\t%s\t%s\t%s\t%s\t%s\n", c.stake, c.current, strings.Join(ratios, ","), c.periods, c.fraction, reward, strings.Join(t.periods, ","))
	}()
	return calculate(t, c).AmountOf("uatom").String()
}

func runAccruals() {
	for _, periods := range []string{"", "2", "3", "233", "4345", "233445"} {
		for _, fraction := range []string{"0", "0.333333333333333333", "1"} {
			runAccrual(accrual{"10.000000000000000005", "11", periods, fraction})
		}
	}
	for _, current := range []string{"4", "3.999999999999999997", "3.999999999999999996"} {
		runAccrual(accrual{"8", current, "3", "0.5"})
	}
}
