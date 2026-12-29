// Run the application's evidence BeginBlocker against a recording staking
// and slashing keeper. Let the Go implementation choose all reads, penalties
// and persisted evidence bytes.
package main

import (
	"bytes"
	"fmt"
	"strings"
	"time"
)

var (
	cons = bytes.Repeat([]byte{0x17}, 20)
	when = time.Unix(1700000000, 123456789).UTC()
)

type scenario struct {
	name          string
	kind          int32
	blocks, nanos int64
	flag          string
}

type recording struct {
	scenario
	calls []string
}

func (r *recording) log(s string) { r.calls = append(r.calls, s) }
func (r *recording) penalty(power, height int64) {
	r.log(fmt.Sprintf("slash(%d,%d)", power, height))
}
func (r *recording) until(t time.Time) {
	r.log(fmt.Sprintf("until(%d,%d)", t.Unix(), t.Nanosecond()))
}

func one(tc scenario, record *string) {
	r := &recording{scenario: tc}
	var status, data string
	defer func() {
		if e := recover(); e != nil {
			if !strings.HasPrefix(fmt.Sprint(e), "expected signing info for validator ") {
				panic(e)
			}
			status = "missing-signing-info"
		}
		if len(r.calls) == 0 {
			r.log("-")
		}
		fmt.Printf("%s\t%d\t%d\t%d\t%s\t%s\t%s\n", tc.name, tc.kind, tc.blocks, tc.nanos, tc.flag, status, strings.Join(r.calls, ","))
		if data != "" {
			if *record != "" && *record != data {
				panic("inconsistent evidence bytes")
			}
			*record = data
		}
	}()
	status, data = r.execute()
}

func main() {
	var record string
	const limit = int64(20 * time.Second)
	for _, tc := range []scenario{
		{"vote", 1, 3, 3, "normal"},
		{"light", 2, 3, 3, "normal"},
		{"unknown", 0, 3, 3, "normal"},
		{"age-equal", 1, 10, limit, "normal"},
		{"time-equal", 1, 11, limit, "normal"},
		{"blocks-equal", 1, 10, limit + 1, "normal"},
		{"both-old", 1, 11, limit + 1, "normal"},
		{"no-params", 1, 11, limit + 1, "no-params"},
		{"future", 1, -1, -1, "normal"},
		{"old-missing", 1, 11, limit + 1, "missing"},
		{"old-unbonded", 1, 11, limit + 1, "unbonded"},
		{"old-no-key", 1, 11, limit + 1, "no-key"},
		{"old-no-info", 1, 11, limit + 1, "no-info"},
	} {
		one(tc, &record)
	}
	for _, flag := range []string{"missing", "unbonded", "unbonding", "no-operator", "no-key", "no-info", "tombstone", "jailed"} {
		one(scenario{flag, 1, 3, 3, flag}, &record)
	}
	if record == "" {
		panic("no stored evidence")
	}
	fmt.Printf("store\t%s\n", record)
}
