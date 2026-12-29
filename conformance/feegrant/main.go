// Compare the two SDK feegrant module versions with each chain's own SDK types.
package main

import (
	"errors"
	"fmt"
	"os"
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

// Each letter represents one unit. Keep nil distinct from an explicit
// empty list at the input. The outputs track numeric balances.
func limits(code string) sdk.Coins {
	if code == "-" {
		return nil
	}
	out := sdk.Coins{}
	for _, name := range []string{"a", "b"} {
		if n := strings.Count(code, name); n > 0 {
			out = append(out, sdk.NewInt64Coin("utoken"+name, int64(n)))
		}
	}
	return out
}

func balance(cs sdk.Coins) string {
	var a, b int64
	for _, c := range cs {
		switch c.Denom {
		case "utokena":
			a = c.Amount.Int64()
		case "utokenb":
			b = c.Amount.Int64()
		default:
			panic(c.Denom)
		}
	}
	return fmt.Sprintf("%d,%d", a, b)
}

func decision(remove bool, err error) string {
	status := "ok"
	if err != nil {
		switch {
		case errors.Is(err, feegrant.ErrFeeLimitExpired):
			status = "expired"
		case errors.Is(err, feegrant.ErrFeeLimitExceeded):
			status = "exceeded"
		default:
			panic(err)
		}
		status += "/" + strings.SplitN(err.Error(), ":", 2)[0]
	}
	return fmt.Sprintf("%t/%s", remove, status)
}

func acceptanceRows() {
	stamp := func(n int64) time.Time { return time.Unix(0, n).UTC() }
	for _, basic := range []string{"-", "empty", "a", "aa", "ab", "aaaab"} {
		for _, fee := range []string{"-", "a", "aa", "b", "aab"} {
			for _, now := range []int64{99, 100, 101} {
				expiry := stamp(100)
				grant := feegrant.BasicAllowance{SpendLimit: limits(basic), Expiration: &expiry}
				ctx := sdk.Context{}.WithBlockTime(stamp(now))
				answer := decision(grant.Accept(ctx, limits(fee), nil))
				fmt.Printf("basic\t%s\t%s\t%d\t100\t%s\t%s\t-\t-\n", basic, fee, now, answer, balance(grant.SpendLimit))
			}
			for _, now := range []int64{99, 100, 101, 110, 111, 150, 151} {
				expiry := stamp(150)
				grant := feegrant.PeriodicAllowance{
					Basic:  feegrant.BasicAllowance{SpendLimit: limits(basic), Expiration: &expiry},
					Period: 10 * time.Nanosecond, PeriodReset: stamp(100),
					PeriodCanSpend: limits("a"), PeriodSpendLimit: limits("aa"),
				}
				ctx := sdk.Context{}.WithBlockTime(stamp(now))
				answer := decision(grant.Accept(ctx, limits(fee), nil))
				fmt.Printf("periodic\t%s\t%s\t%d\t150\t%s\t%s\t%s\t%d\n", basic, fee, now, answer, balance(grant.Basic.SpendLimit), balance(grant.PeriodCanSpend), grant.PeriodReset.UnixNano())
			}
		}
	}
}

func main() {
	if len(os.Args) == 2 && os.Args[1] == "accept" {
		acceptanceRows()
		return
	}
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
