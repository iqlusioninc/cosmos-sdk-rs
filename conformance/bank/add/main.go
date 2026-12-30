// Compare NewCoins, Coins.Add and Coins.SafeSub, including repeated denominations.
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
		c := sdk.NewInt64Coin("aaa", 1)
		c.Denom = d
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

func normalized(input sdk.Coins) (answer string) {
	defer func() {
		if p := recover(); p != nil {
			answer = "panic " + fmt.Sprint(p)
		}
	}()
	return text(sdk.NewCoins(input...))
}

func main() {
	const max = "115792089237316195423570985008687907853269984665640564039457584007913129639935"
	if len(os.Args) == 2 && os.Args[1] == "compare" {
		lists := []string{
			"", "aaa=0", "aaa=1", "aaa=2", "aaa=-1", "aaa=" + max, "bbb=1", "bbb=0",
			"bbb=-1", "aaa=1 bbb=1", "aaa=2 bbb=0", "aaa=0 ccc=1", "bbb=3 aaa=2",
			"aaa=1 aaa=2", "aaa=2 aaa=1 aaa=0", "aaa=1 ccc=1 bbb=1",
		}
		for _, left := range lists {
			for _, right := range lists {
				a, b := coins(left), coins(right)
				fmt.Printf("%s\t%s\t%t %t %t %t %t\n", left, right,
					a.DenomsSubsetOf(b), a.IsAllGT(b), a.IsAllGTE(b), a.IsAnyGT(b), a.IsAnyGTE(b))
			}
		}
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "new" {
		for _, row := range []string{
			"", "aaa=0", "aaa=0 aaa=2", "aaa=2 aaa=0", "aaa=2 aaa=2", "ccc=1 aaa=2 bbb=3",
			"ccc=0 aaa=0 bbb=0", "ccc=1 aaa=0 bbb=3", "ccc=1 aaa=1 ccc=2", "aaa=-1",
			"bbb=-1 aaa=2", "ccc=3 bbb=-1 aaa=2", "aaa=-2 aaa=3", "aaa=1 aaa=-2",
			"a=0", "a=1", "123=2", "aaa=1 b=2", "aβ=1", "xβδ=9", "s٣=1",
			"ABC=1 abc=2 ibc/FF=3", "abc=2 ABC=1 abc=0", "aaa=0 bad!=0 bbb=3",
			"aaa=" + max, "aaa=-" + max, strings.Repeat("a", 128) + "=1", strings.Repeat("a", 129) + "=2",
			"abc=1 xyz=2 abc=0 xyz=0", "=1", "abc=1 ABC=0 123=-2", "ccc=9 aaa=0 aaa=2 bbb=0",
		} {
			balance := coins("aaa=1 aaa=3 bbb=3 ccc=1")
			// Quote the diagnostics to retain the final space for the empty denomination.
			fmt.Printf("%s\t%q\t%q\n", row, normalized(coins(row)), sub(balance, coins(row)))
		}
		return
	}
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
