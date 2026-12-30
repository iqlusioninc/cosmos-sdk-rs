// Compare MsgMultiSend counts and denomination totals across SDK versions.
package main

import (
	"bytes"
	"fmt"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

// Each party already has valid, positive, ordered coins.
func parties(raw string, add func(string, sdk.Coins)) {
	for i, party := range strings.Fields(raw) {
		var coins sdk.Coins
		for _, value := range strings.Split(party, ",") {
			denom, n, found := strings.Cut(value, ":")
			if !found {
				panic(value)
			}
			c := sdk.Coin{Denom: denom}
			if err := c.Amount.Unmarshal([]byte(n)); err != nil {
				panic(err)
			}
			coins = append(coins, c)
		}
		add(sdk.AccAddress(bytes.Repeat([]byte{byte(i + 1)}, 20)).String(), coins)
	}
}

func outcome(msg *bank.MsgMultiSend) (text string) {
	defer func() {
		if r := recover(); r != nil {
			text = "panic: " + fmt.Sprint(r)
		}
	}()
	if err := validate(msg); err != nil {
		code, ok := err.(interface{ ABCICode() uint32 })
		if !ok {
			return "unexpected: " + err.Error()
		}
		return fmt.Sprintf("%d: %s", code.ABCICode(), err)
	}
	return "ok"
}

func main() {
	const max = "aaa:115792089237316195423570985008687907853269984665640564039457584007913129639935"
	for _, pair := range [][2]string{
		{"", ""}, {"", "aaa:1"}, {"aaa:1", ""}, {"aaa:1 aaa:2", ""},
		{"aaa:1", "aaa:1"}, {"aaa:1", "aaa:2"}, {"aaa:3", "aaa:1 aaa:2"},
		{"aaa:3", "aaa:1 aaa:3"}, {"aaa:1", "bbb:1"}, {"aaa:1", "aaa:1 bbb:1"},
		{"aaa:1 bbb:1", "aaa:1,bbb:1"}, {"aaa:1 aaa:2", "aaa:3"}, {"aaa:3 bbb:1", "aaa:1 aaa:2"},
		{"aaa:1,bbb:1", "aaa:1,ccc:1"}, {"aaa:1,bbb:1", "aaa:2,ccc:1"},
		{"aaa:2,bbb:4", "bbb:3 aaa:1,bbb:1 aaa:1"},
		{"aaa:2,bbb:4", "bbb:4 aaa:1 aaa:1"},
		{max, max}, {max, max + " aaa:1"}, {max + " aaa:1", max},
	} {
		msg := new(bank.MsgMultiSend)
		parties(pair[0], func(a string, c sdk.Coins) { msg.Inputs = append(msg.Inputs, bank.Input{Address: a, Coins: c}) })
		parties(pair[1], func(a string, c sdk.Coins) { msg.Outputs = append(msg.Outputs, bank.Output{Address: a, Coins: c}) })
		fmt.Printf("%s\t%s\t%s\n", pair[0], pair[1], outcome(msg))
	}
}
