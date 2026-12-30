// Give each entry a distinct amount so the answer identifies the selected coin.
package main

import (
	"fmt"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"strings"
)

func main() {
	for _, row := range []string{
		"", "aaa", "aaa bbb", "aaa bbb ccc", "aaa bbb ccc ddd",
		"aaa bbb ccc ddd eee", "aaa bbb ccc ddd eee fff ggg hhh",
		"aaa aaa", "aaa aaa aaa", "aaa bbb bbb ccc", "aaa bbb bbb bbb ccc",
		"ccc bbb aaa", "bbb aaa ccc", "aaa ccc bbb ddd", "aaa bbb ccc aaa",
		"aaa bbb ddd ccc eee", "aaa aaa bbb bbb ccc ccc", "aa aab aaa ab",
		"ibc/01 ibc/02 uosmo utia",
	} {
		var coins sdk.Coins
		var decimals sdk.DecCoins
		for i, d := range strings.Fields(row) {
			c := sdk.NewInt64Coin("utest", int64(i+1))
			decimal := sdk.NewDecCoin(c.Denom, c.Amount)
			c.Denom = d
			decimal.Denom = d
			decimals = append(decimals, decimal)
			coins = append(coins, c)
		}
		fmt.Print(row)
		for _, needle := range strings.Fields("aa aaa bbb ccc ddd hhh ibc/02 uosmo utia zzz") {
			found, coin := coins.Find(needle)
			if needle != "aa" {
				// Older SDK releases validate the query before the decimal lookup.
				got := decimals.AmountOf(needle)
				if (!found && !got.IsZero()) || (found && !got.TruncateInt().Equal(coin.Amount)) {
					panic(fmt.Sprintf("different decimal match for %q in %q", needle, row))
				}
			}
			if found {
				fmt.Print("\t", coin.Amount.String())
			} else {
				fmt.Print("\t0")
			}
		}
		fmt.Println()
	}
}
