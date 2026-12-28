package main

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"strings"

	authtypes "github.com/cosmos/cosmos-sdk/x/auth/types"
)

func (r *records) has(key []byte) bool {
	r.log = append(r.log, fmt.Sprintf("has(%x)", key))
	return r.values[string(key)] != nil
}

func (r *records) remove(key []byte) {
	r.log = append(r.log, fmt.Sprintf("del(%x)", key))
	delete(r.values, string(key))
}

func mutate(r *records, op string, number uint64) (result string) {
	defer func() {
		if err := recover(); err != nil {
			switch {
			case strings.Contains(fmt.Sprint(err), "index uniqueness"):
				result = "conflict"
			case op == "remove" && strings.Contains(fmt.Sprint(err), "collections: not found"):
				result = "absent"
			default:
				panic(err)
			}
		}
	}()
	ak, ctx := accountKeeper(r)
	account := authtypes.NewBaseAccount(bytes.Repeat([]byte{7}, 20), nil, number, 0)
	if op == "set" {
		ak.SetAccount(ctx, account)
	} else {
		ak.RemoveAccount(ctx, account)
	}
	return "ok"
}

// Vary the number passed to RemoveAccount independently of the stored
// account. Collections removes the stored index, v0.46 the supplied one.
func indexes() {
	for _, op := range []string{"set", "remove"} {
		for _, old := range []int{-1, 0, 37} {
			for _, number := range []uint64{0, 37, 38} {
				for _, occupied := range []bool{false, true} {
					r := records{values: map[string][]byte{}}
					if old >= 0 {
						if mutate(&r, "set", uint64(old)) != "ok" {
							panic("setup conflict")
						}
					}
					if occupied {
						key := binary.BigEndian.AppendUint64([]byte("accountNumber"), number)
						r.values[string(key)] = bytes.Repeat([]byte{9}, 20)
					}
					r.log = nil
					result := mutate(&r, op, number)
					fmt.Printf("index\t%s\t%d\t%d\t%t\t%s\t%s\n", op, old, number, occupied, result, strings.Join(r.log, ","))
				}
			}
		}
	}
}
