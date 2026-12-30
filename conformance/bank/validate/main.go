// Compare raw sdk.Coins.Validate results before constructors sort or drop zeroes.
package main

import (
	"fmt"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
)

func outcome(coins sdk.Coins) (result string) {
	defer func() {
		if r := recover(); r != nil {
			result = "panic: " + fmt.Sprint(r)
		}
	}()
	if err := coins.Validate(); err != nil {
		return err.Error()
	}
	return "ok"
}

func main() {
	cases := []string{
		"", "aaa:1", "aaa:1 bbb:2", "ab:1", "1aa:1", "aaa:0", "aaa:-3",
		"aaa:1 bbb:0", "aaa:1 bbb:-3", "aaa:1 aaa:0", "bbb:1 aaa:0", "bbb:1 aa:0",
		"aaa:1 bbb:2 aaa:1", "aaa:1 bbb:2 ccc:3 bbb:nil", "aaa:1 ccc:1 bbb:nil",
		"aaa:nil", "aaa:1 bbb:nil", "aa:nil", "aaa:1 aa:nil", "aaa:1 aaa:nil",
		"aaa:0 bbb:nil", "aaa:nil aa:0", "aaa:1 bbb:0 ccc:nil", "aaa:1 aaa:1 bbb:nil",
		"u東:1", "aaa:1 u東:nil", "aaa:1 u٩:2", "foo/bar:3 foo:baz:2", "foo_AB:1 foo_ZZ:1",
		strings.Repeat("a", 128) + ":1", strings.Repeat("z", 129) + ":nil",
	}
	for _, row := range cases {
		coins := sdk.Coins{}
		for _, entry := range strings.Fields(row) {
			i := strings.LastIndexByte(entry, ':')
			c := sdk.Coin{Denom: entry[:i]}
			if amount := entry[i+1:]; amount != "nil" {
				if err := c.Amount.Unmarshal([]byte(amount)); err != nil {
					panic(err)
				}
			}
			coins = append(coins, c)
		}
		fmt.Printf("%s\t%s\n", row, outcome(coins))
	}
}
