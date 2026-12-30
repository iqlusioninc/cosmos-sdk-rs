// Compare Coins.Add and Coins.SafeSub, including repeated denominations.
package main

import (
	"fmt"
	"os"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
)

func coins(raw string) sdk.Coins {
	var out sdk.Coins
	for _, part := range strings.Fields(raw) {
		d, n, ok := strings.Cut(part, "=")
		if !ok {
			panic("bad input")
		}
		c := sdk.NewInt64Coin(d, 1)
		if err := c.Amount.Unmarshal([]byte(n)); err != nil {
			panic(err)
		}
		out = append(out, c)
	}
	return out
}

func result(left, right sdk.Coins) (answer string) {
	defer func() {
		if p := recover(); p != nil {
			answer = "panic " + fmt.Sprint(p)
		}
	}()
	return text(left.Add(right...))
}

func text(sum sdk.Coins) string {
	var out []string
	for _, c := range sum {
		out = append(out, c.Denom+"="+c.Amount.String())
	}
	if len(out) == 0 {
		return "-"
	}
	return strings.Join(out, " ")
}

func sub(left, right sdk.Coins) (answer string) {
	defer func() {
		if p := recover(); p != nil {
			answer = "panic " + fmt.Sprint(p)
		}
	}()
	diff, negative := left.SafeSub(right...)
	return fmt.Sprintf("%t %s", negative, text(diff))
}

func main() {
	const max = "115792089237316195423570985008687907853269984665640564039457584007913129639935"
	if len(os.Args) == 2 && os.Args[1] == "subtract" {
		for _, row := range [][2]string{
			{}, {"aaa=0", ""}, {"", "aaa=2"}, {"aaa=3", "aaa=2"}, {"aaa=4", "aaa=4"},
			{"aaa=1", "aaa=2"}, {"aaa=1 aaa=4 bbb=3", "aaa=2 bbb=3"},
			{"aaa=1 aaa=2 bbb=3", "aaa=4 bbb=2"},
			{"aaa=2 bbb=3", "bbb=1 ccc=1"}, {"aaa=-3", "aaa=2"},
			{"aaa=9 bbb=10 ccc=11", "aaa=4 ccc=11 ddd=1"},
			{"ccc=1 aaa=2", "aaa=1"}, {"aaa=" + max, "aaa=" + max},
			{"aaa=" + max + " aaa=1", "aaa=1"}, {"aaa=-" + max, "aaa=1"},
			{"aaa=1 aaa=-1 bbb=2", "bbb=2"},
		} {
			fmt.Printf("%s\t%s\t%s\n", row[0], row[1], sub(coins(row[0]), coins(row[1])))
		}
		return
	}
	for _, row := range [][2]string{
		{}, {"aaa=0", ""}, {"", "aaa=1 bbb=0"}, {"aaa=4", "aaa=-4"},
		{"aaa=1 aaa=2 bbb=3", "aaa=4 bbb=1 bbb=-2"},
		{"aaa=0 bbb=2", "aaa=1 ccc=0"}, {"aaa=-3 aaa=-2", "aaa=2"},
		{"aaa=4 bbb=5 ddd=6", "bbb=-5 ccc=8 ddd=-2 eee=7"},
		{"aaa=3", "aaa=-4 bbb=-1"}, {"aaa=2 bbb=7", "aaa=-2 bbb=-7"},
		{"ccc=1 aaa=1", ""}, {"", "ccc=1 aaa=1"}, {"ccc=1 aaa=1", "zzz=1 bbb=2"},
		{"aaa=1", "bbb=2 aaa=1"}, {"aaa=1 bbb=2 aaa=3", "aaa=4"},
		{"aaa=" + max, "aaa=-1"}, {"aaa=" + max, "aaa=1"},
		{"aaa=" + max + " aaa=1", "aaa=-1"}, {"aaa=" + max + " aaa=-1", "aaa=1"},
		{"aaa=-" + max, "aaa=-1"}, {"aaa=1", "aaa=" + max + " aaa=-1"},
		{"aaa=" + max + " aaa=1", "bbb=1 aaa=2"},
		{"aaa=5 aaa=-5 aaa=7", "aaa=6 aaa=-4 aaa=-1"},
		{"ABC=1 aaa=3 ibc/FF=7", "aaa=-3 abc=2"},
	} {
		fmt.Printf("%s\t%s\t%s\n", row[0], row[1], result(coins(row[0]), coins(row[1])))
	}
}
