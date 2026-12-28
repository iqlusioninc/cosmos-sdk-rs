// Exercise x/auth's real account-number keeper with a recorded store.
package main

import (
	"encoding/binary"
	"encoding/hex"
	"fmt"
	"math"
	"strings"
)

const legacy = "globalAccountNumber"

type records struct {
	values map[string][]byte
	log    []string
}

func (r *records) read(key []byte) []byte {
	r.log = append(r.log, fmt.Sprintf("get(%x)", key))
	return r.values[string(key)]
}

func (r *records) write(key, value []byte) {
	// Keep primary account bytes opaque. The trace checks the operation
	// order and the raw address stored in the number index.
	if len(key) == 21 && key[0] == 1 {
		if len(value) == 0 {
			panic("empty account encoding")
		}
		r.log = append(r.log, fmt.Sprintf("set(%x,account)", key))
	} else {
		r.log = append(r.log, fmt.Sprintf("set(%x,%x)", key, value))
	}
	r.values[string(key)] = value
}

func encoded(b []byte) string {
	if b == nil {
		return "-"
	}
	if len(b) == 0 {
		return "empty"
	}
	return hex.EncodeToString(b)
}

func next(r *records) (result string) {
	defer func() {
		if recover() != nil {
			result = "invalid"
		}
	}()
	return fmt.Sprint(allocate(r))
}

func main() {
	primary := [][]byte{nil, {}, {1}, {0, 0, 0, 0, 0, 0, 0, 0, 1}}
	for _, n := range []uint64{0, 1, 42, 4_735_537, math.MaxInt64, math.MaxUint64} {
		primary = append(primary, binary.BigEndian.AppendUint64(nil, n))
	}
	old := [][]byte{nil, {}, {8, 0}, {8, 1}, {8, 37}, {8, 128, 1}, {8, 1, 8, 42}, {8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 1}, {8}}
	for _, p := range primary {
		for _, l := range old {
			r := records{values: map[string][]byte{"\x02": p, legacy: l}}
			first := next(&r)
			if first == "invalid" && len(r.log) == 0 {
				panic("keeper did not read its store")
			}
			fmt.Printf("%s\t%s\t%s\t%s\n", encoded(p), encoded(l), first, strings.Join(r.log, ","))
		}
	}
	indexes()
}
