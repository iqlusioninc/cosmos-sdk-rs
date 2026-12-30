package main

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"testing"

	sdk "github.com/cosmos/cosmos-sdk/types"
)

// Keep the bank and stores real. Record the order of its events relative
// to account reads and the two Osmosis callbacks. Observe the message
// cache before a rejected transfer would be rolled back.
func stakeCall(op, scenario string) string {
	module := sdk.AccAddress(bytes.Repeat([]byte{2}, 20))
	user := sdk.AccAddress(bytes.Repeat([]byte{1}, 20))
	var ctx sdk.Context
	var calls []string
	index := 0
	flush := func() {
		events := ctx.EventManager().Events()
		for _, ev := range events[index:] {
			calls = append(calls, ev.Type)
		}
		index = len(events)
	}
	observe := func(kind string, addr sdk.AccAddress) bool {
		flush()
		name := "user"
		if addr.Equals(module) {
			name = "module"
		} else if !addr.Equals(user) {
			panic("unexpected address")
		}
		calls = append(calls, kind+"-"+name)
		return scenario != "missing-"+name
	}
	ctx, key, k := observedKeeper(scenario, observe)
	db := ctx.KVStore(key)
	balance := func(a sdk.AccAddress) []byte {
		return append(append([]byte{2, 20}, a...), []byte("utest")...)
	}
	db.Set(balance(module), []byte("7"))
	db.Set(balance(user), []byte("5"))
	amount := coins(3)
	switch scenario {
	case "over":
		amount = coins(9)
	case "empty":
		amount = nil
	case "invalid":
		amount = sdk.Coins{sdk.NewInt64Coin("utest", 0)}
	case "full":
		if op == "delegate" {
			amount = coins(5)
		} else {
			amount = coins(7)
		}
	}
	var err error
	if op == "delegate" {
		err = k.DelegateCoins(ctx, user, module, amount)
	} else {
		err = k.UndelegateCoins(ctx, module, user, amount)
	}
	flush()
	read := func(a sdk.AccAddress) string {
		raw := db.Get(balance(a))
		if len(raw) == 0 {
			return "0"
		}
		return string(raw)
	}
	return fmt.Sprintf("%s\t%s\t%t\t%s\t%s\t%s\n", op, scenario, err == nil, strings.Join(calls, ","), read(user), read(module))
}

func TestStake(t *testing.T) {
	var rows strings.Builder
	for _, op := range []string{"delegate", "refund"} {
		for _, scenario := range []string{"ok", "empty", "full", "invalid", "missing-module", "missing-user", "block", "over"} {
			rows.WriteString(stakeCall(op, scenario))
		}
	}
	if err := os.WriteFile(os.Getenv("STAKE_FIXTURE"), []byte(rows.String()), 0600); err != nil {
		t.Fatal(err)
	}
}
