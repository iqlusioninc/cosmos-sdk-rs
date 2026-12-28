// Compare the two SDK feegrant module versions with each chain's own SDK types.
package main

import (
	"errors"
	"fmt"
	"strings"
	"time"

	store "cosmossdk.io/store/types"
	"cosmossdk.io/x/feegrant"
	sdk "github.com/cosmos/cosmos-sdk/types"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

func checked(allowed []string, messages []sdk.Msg, limit uint64) (result string, gas uint64) {
	meter := store.NewGasMeter(limit)
	defer func() {
		gas = meter.GasConsumed()
		if p := recover(); p != nil {
			exhausted, ok := p.(store.ErrorOutOfGas)
			if !ok || exhausted.Descriptor != "check msg" {
				panic(p)
			}
			result = "gas"
		}
	}()
	allowance, err := feegrant.NewAllowedMsgAllowance(&feegrant.BasicAllowance{}, allowed)
	if err != nil {
		panic(err)
	}
	remove, err := allowance.Accept(sdk.Context{}.WithGasMeter(meter), nil, messages)
	if remove {
		panic("unexpected removal")
	}
	if errors.Is(err, feegrant.ErrMessageNotAllowed) {
		return "deny", 0
	}
	if err != nil {
		panic(err)
	}
	return "allow", 0
}

func coins(codes string) (out sdk.Coins) {
	for _, code := range codes {
		out = append(out, sdk.NewInt64Coin("utoken"+string(code), 2))
	}
	return
}

func main() {
	send, multi := &bank.MsgSend{}, &bank.MsgMultiSend{}
	s, m := sdk.MsgTypeURL(send), sdk.MsgTypeURL(multi)
	for _, allowed := range [][]string{nil, {s}, {m}, {m, s}, {s, s, m}, {m, "/other", m, s}, {"/other", "/other"}} {
		for _, msgs := range [][]sdk.Msg{nil, {send}, {multi}, {send, multi, send}, {multi, multi, send}, {multi, send, multi, send}} {
			var urls []string
			for _, msg := range msgs {
				urls = append(urls, sdk.MsgTypeURL(msg))
			}
			for _, limit := range []uint64{0, 10, 20, 30, 40, 50, 1000} {
				result, gas := checked(allowed, msgs, limit)
				fmt.Printf("filter\t%s\t%s\t%d\t%s\t%d\n", strings.Join(allowed, ","), strings.Join(urls, ","), limit, result, gas)
			}
		}
	}
	for _, basic := range []string{"", "a", "b", "c", "ac", "abc", "abcef", "abcdef"} {
		for _, period := range []string{"a", "b", "ac", "abc", "ce", "cdf", "abcdef", "z"} {
			grant := feegrant.PeriodicAllowance{
				Basic:  feegrant.BasicAllowance{SpendLimit: coins(basic)},
				Period: time.Hour, PeriodSpendLimit: coins(period),
			}
			err := grant.ValidateBasic()
			if err != nil && !strings.Contains(err.Error(), "period spend limit has different currency") {
				panic(err)
			}
			fmt.Printf("period\t%s\t%s\t%t\n", basic, period, err == nil)
		}
	}
}
