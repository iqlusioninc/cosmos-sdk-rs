package main

import (
	"fmt"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	"os"
	"testing"
)

// Compare the raw total, even when a nonzero Osmosis supply offset is present.
func supplyChange(op, total string, amount int) (result string) {
	ctx, key, k := moduleKeeper()
	db := ctx.KVStore(key)
	raw := []byte("\x00utest")
	if total != "" {
		db.Set(raw, []byte(total))
	}
	offset := []byte("\x58utest")
	db.Set(offset, []byte("-2"))
	who := auth.NewModuleAddress("factory")
	balanceKey := append(append([]byte{2, 20}, who...), []byte("utest")...)
	db.Set(balanceKey, []byte("999"))
	defer func() {
		if err := recover(); err != nil {
			result = fmt.Sprintf("panic:%v", err)
		}
	}()
	var err error
	if op == "mint" {
		err = k.MintCoins(ctx, "factory", coins(amount))
	} else {
		err = k.BurnCoins(ctx, "factory", coins(amount))
	}
	if err != nil {
		return "error:" + err.Error()
	}
	if string(db.Get(offset)) != "-2" {
		panic("modified offset")
	}
	if !db.Has(raw) {
		return "remove"
	}
	return "set:" + string(db.Get(raw))
}

func TestModuleSupply(t *testing.T) {
	const maxInt = "115792089237316195423570985008687907853269984665640564039457584007913129639935"
	cases := []struct {
		op, total string
		amount    int
	}{
		{"mint", "", 42}, {"mint", "7", 3}, {"mint", maxInt, 1},
		{"burn", "7", 3}, {"burn", "7", 7}, {"burn", "7", 10}, {"burn", "", 1}, {"burn", maxInt, 1},
	}
	var output string
	for _, c := range cases {
		result := supplyChange(c.op, c.total, c.amount)
		output += fmt.Sprintf("%s\t%s\t%d\t%s\n", c.op, c.total, c.amount, result)
	}
	if err := os.WriteFile(os.Getenv("MODULE_SUPPLY_FIXTURE"), []byte(output), 0600); err != nil {
		t.Fatal(err)
	}
}
